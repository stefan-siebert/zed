//! The clipboard against another X11 client, on the X server `DISPLAY` names.
//!
//! Ignored, as they take that server's clipboard. Run them on one of its own:
//!
//! ```text
//! env -u WAYLAND_DISPLAY -u DISPLAY WLR_BACKENDS=headless WLR_LIBINPUT_NO_DEVICES=1 \
//!     cage -- cargo test -p gpui_linux --lib live_tests -- --ignored
//! ```

use super::*;
use std::sync::mpsc;
use x11rb::protocol::xfixes::{ConnectionExt as _, SelectionEventMask};

/// One clipboard, one test at a time.
static TURN: Mutex<()> = parking_lot::const_mutex(());

fn clipboard() -> Clipboard {
    Clipboard::new(&display()).expect("an X server in DISPLAY")
}

fn display() -> String {
    std::env::var("DISPLAY").expect("DISPLAY")
}

fn text(item: ClipboardItem) -> String {
    item.text().expect("text")
}

/// `length` bytes of text in which a lost, doubled or swapped part shows.
fn long_text(length: usize) -> String {
    let mut text = String::with_capacity(length + 16);
    let mut line = 0;
    while text.len() < length {
        text.push_str(&format!("{line}\n"));
        line += 1;
    }
    text.truncate(length);
    text
}

/// Another program.
struct Peer {
    context: XContext,
    atoms: Atoms,
}

/// How a [`Peer`] that has the clipboard answers.
#[derive(Clone, Copy)]
enum Answer {
    /// In parts of `chunk` bytes, `pause` between them; gone after `stops_after`.
    InParts {
        chunk: usize,
        pause: Duration,
        stops_after: Option<usize>,
    },
    /// Never: the program hangs.
    Never,
}

impl Peer {
    fn new() -> Self {
        let context = XContext::new(&display()).expect("an X server in DISPLAY");
        let atoms = Atoms::new(&context.conn)
            .expect("atoms")
            .reply()
            .expect("atoms");
        Self { context, atoms }
    }

    /// What the clipboard's owner answers for `target`.
    fn fetch(&self, target: Atom) -> Option<Vec<u8>> {
        let conn = &self.context.conn;
        let property = self.atoms.ARBOARD_CLIPBOARD;
        conn.convert_selection(
            self.context.win_id,
            self.atoms.CLIPBOARD,
            target,
            property,
            Time::CURRENT_TIME,
        )
        .expect("asked");
        conn.flush().expect("asked");
        let take = || {
            conn.get_property(
                true,
                self.context.win_id,
                property,
                AtomEnum::ANY,
                0,
                u32::MAX / 4,
            )
            .expect("read")
            .reply()
            .expect("read")
        };
        let mut parts: Option<Vec<u8>> = None;
        loop {
            match self.next_event(Duration::from_secs(5))? {
                Event::SelectionNotify(event) if event.property == NONE => return None,
                Event::SelectionNotify(_) => {
                    let whole = take();
                    if whole.type_ != self.atoms.INCR {
                        return Some(whole.value);
                    }
                    parts = Some(Vec::new());
                }
                Event::PropertyNotify(event)
                    if event.atom == property && event.state == Property::NEW_VALUE =>
                {
                    if let Some(parts) = &mut parts {
                        let part = take();
                        if part.type_ == NONE {
                            continue;
                        }
                        if part.value.is_empty() {
                            return Some(std::mem::take(parts));
                        }
                        parts.extend(part.value);
                    }
                }
                _ => {}
            }
        }
    }

    fn next_event(&self, patience: Duration) -> Option<Event> {
        let end = Instant::now() + patience;
        while Instant::now() < end {
            if let Some(event) = self.context.conn.poll_for_event().expect("connected") {
                return Some(event);
            }
            std::thread::sleep(Duration::from_micros(200));
        }
        None
    }

    fn take_clipboard(&self) {
        let conn = &self.context.conn;
        conn.set_selection_owner(
            self.context.win_id,
            self.atoms.CLIPBOARD,
            Time::CURRENT_TIME,
        )
        .expect("taken");
        conn.sync().expect("taken");
    }

    /// Own the clipboard with `content` as text until somebody else does, on
    /// a thread of its own.
    fn own(content: Vec<u8>, answer: Answer) -> std::thread::JoinHandle<()> {
        let (taken, wait) = mpsc::channel();
        let thread = std::thread::spawn(move || {
            let peer = Self::new();
            peer.take_clipboard();
            taken.send(()).expect("waited for");
            while let Some(event) = peer.next_event(Duration::from_secs(60)) {
                match (event, answer) {
                    (Event::SelectionClear(_), _) => return,
                    (Event::SelectionRequest(request), Answer::InParts { .. }) => {
                        if !peer.hand_out(&request, &content, answer) {
                            return;
                        }
                    }
                    _ => {}
                }
            }
        });
        wait.recv().expect("the peer took the clipboard");
        thread
    }

    /// Whether the peer is still there afterwards.
    fn hand_out(&self, request: &SelectionRequestEvent, content: &[u8], answer: Answer) -> bool {
        let Answer::InParts {
            chunk,
            pause,
            stops_after,
        } = answer
        else {
            return true;
        };
        let conn = &self.context.conn;
        let (window, property) = (request.requestor, request.property);
        let mut answered = property;
        if request.target == self.atoms.TARGETS {
            conn.change_property32(
                PropMode::REPLACE,
                window,
                property,
                self.atoms.ATOM,
                &[self.atoms.UTF8_STRING],
            )
            .expect("sent");
        } else if request.target == self.atoms.UTF8_STRING {
            conn.change_window_attributes(
                window,
                &ChangeWindowAttributesAux::new().event_mask(EventMask::PROPERTY_CHANGE),
            )
            .expect("sent");
            conn.change_property32(
                PropMode::REPLACE,
                window,
                property,
                self.atoms.INCR,
                &[content.len() as u32],
            )
            .expect("sent");
        } else {
            answered = NONE;
        }
        conn.send_event(
            false,
            window,
            EventMask::NO_EVENT,
            SelectionNotifyEvent {
                response_type: SELECTION_NOTIFY_EVENT,
                sequence: 0,
                time: request.time,
                requestor: window,
                selection: request.selection,
                target: request.target,
                property: answered,
            },
        )
        .expect("sent");
        conn.flush().expect("sent");
        if request.target != self.atoms.UTF8_STRING {
            return true;
        }
        for (index, part) in content.chunks(chunk).chain([&[][..]]).enumerate() {
            loop {
                match self.next_event(Duration::from_secs(5)) {
                    Some(Event::PropertyNotify(event))
                        if event.window == window
                            && event.atom == property
                            && event.state == Property::DELETE =>
                    {
                        break;
                    }
                    Some(_) => {}
                    // Whoever asked has given up.
                    None => return true,
                }
            }
            if stops_after == Some(index) {
                return false;
            }
            std::thread::sleep(pause);
            conn.change_property8(
                PropMode::REPLACE,
                window,
                property,
                self.atoms.UTF8_STRING,
                part,
            )
            .expect("sent");
            conn.flush().expect("sent");
        }
        true
    }
}

/// More than fits into one X11 request (16 MB): a list of 200 000 files. And
/// the clipboard goes on working after it.
#[test]
#[ignore = "takes the clipboard of the X server in DISPLAY"]
fn what_is_too_long_for_one_request_arrives_whole() {
    let _turn = TURN.lock();
    let clipboard = clipboard();
    let peer = Peer::new();
    for length in [0, 1, 100_000, 5_000_000, 40_000_000, 3] {
        let copied = long_text(length);
        clipboard
            .set_text(
                Cow::Borrowed(&copied),
                ClipboardKind::Clipboard,
                WaitConfig::None,
            )
            .unwrap_or_else(|error| panic!("{length} bytes are not copied: {error}"));
        let fetched = peer
            .fetch(peer.atoms.UTF8_STRING)
            .unwrap_or_else(|| panic!("no answer for {length} bytes"));
        assert!(
            fetched == copied.as_bytes(),
            "{} of {length} bytes arrived, or other ones",
            fetched.len()
        );
    }
}

/// Two programs fetch at once (a clipboard manager and the one pasted into),
/// one goes away in the middle, and something else is copied meanwhile: what
/// was begun is finished with what it began with.
#[test]
#[ignore = "takes the clipboard of the X server in DISPLAY"]
fn several_fetch_at_once_and_one_vanishes() {
    let _turn = TURN.lock();
    let clipboard = clipboard();
    let copied = long_text(40_000_000);
    clipboard
        .set_text(
            Cow::Borrowed(&copied),
            ClipboardKind::Clipboard,
            WaitConfig::None,
        )
        .expect("copied");
    let gone = Peer::new();
    gone.context
        .conn
        .convert_selection(
            gone.context.win_id,
            gone.atoms.CLIPBOARD,
            gone.atoms.UTF8_STRING,
            gone.atoms.ARBOARD_CLIPBOARD,
            Time::CURRENT_TIME,
        )
        .expect("asked");
    gone.context.conn.flush().expect("asked");
    assert!(gone.next_event(Duration::from_secs(5)).is_some());
    let fetching: Vec<_> = (0..2)
        .map(|_| {
            std::thread::spawn(|| {
                let peer = Peer::new();
                peer.fetch(peer.atoms.UTF8_STRING)
            })
        })
        .collect();
    drop(gone);
    for fetched in fetching {
        let fetched = fetched.join().expect("no panic").expect("an answer");
        assert!(fetched == copied.as_bytes(), "{} bytes", fetched.len());
    }
    clipboard
        .set_text("next".into(), ClipboardKind::Clipboard, WaitConfig::None)
        .expect("copied");
    let peer = Peer::new();
    assert_eq!(
        peer.fetch(peer.atoms.UTF8_STRING).as_deref(),
        Some(&b"next"[..])
    );
}

/// Every format the file managers ask for is there, and comes back as the
/// same files, whichever of them another program offers.
#[test]
#[ignore = "takes the clipboard of the X server in DISPLAY"]
fn files_are_offered_in_every_format() {
    let _turn = TURN.lock();
    let clipboard = clipboard();
    let peer = Peer::new();
    for operation in [gpui::FileOperation::Copy, gpui::FileOperation::Move] {
        let item = ClipboardItem {
            entries: vec![
                gpui::ClipboardEntry::ExternalPaths(gpui::ExternalPaths(
                    vec!["/tmp/a b".into(), "/tmp/Übung".into()].into(),
                )),
                gpui::ClipboardEntry::FileOperation(operation),
            ],
        };
        clipboard
            .set_files(&item, ClipboardKind::Clipboard, WaitConfig::None)
            .expect("copied");
        let formats = file_clipboard::formats_of(&item);
        assert!(formats.len() >= 3);
        for (name, bytes) in formats {
            let target = peer
                .context
                .conn
                .intern_atom(false, name.as_bytes())
                .expect("asked")
                .reply()
                .expect("an atom")
                .atom;
            assert_eq!(peer.fetch(target), Some(bytes), "{name}");
        }
    }
}

/// A program hands out a long list in parts, and the computer is busy.
#[test]
#[ignore = "takes the clipboard of the X server in DISPLAY"]
fn a_slow_program_s_parts_are_waited_for() {
    let _turn = TURN.lock();
    let clipboard = clipboard();
    for pause in [0, 5, 20, 300] {
        let content = long_text(1_000_000);
        let owner = Peer::own(
            content.clone().into_bytes(),
            Answer::InParts {
                chunk: 262_144,
                pause: Duration::from_millis(pause),
                stops_after: None,
            },
        );
        let item = clipboard
            .get_any(ClipboardKind::Clipboard)
            .unwrap_or_else(|error| panic!("a pause of {pause} ms: {error}"));
        assert!(text(item) == content, "a pause of {pause} ms: other text");
        Peer::new().take_clipboard();
        owner.join().expect("no panic");
    }
}

/// Part of a list is no list: pasting it would leave files out unsaid.
#[test]
#[ignore = "takes the clipboard of the X server in DISPLAY"]
fn a_program_that_dies_in_the_middle_gives_nothing() {
    let _turn = TURN.lock();
    let clipboard = clipboard();
    let owner = Peer::own(
        long_text(1_000_000).into_bytes(),
        Answer::InParts {
            chunk: 262_144,
            pause: Duration::ZERO,
            stops_after: Some(2),
        },
    );
    let started = Instant::now();
    assert!(clipboard.get_any(ClipboardKind::Clipboard).is_err());
    assert!(
        started.elapsed() < LONG_TIMEOUT_DUR + Duration::from_secs(1),
        "{:?}",
        started.elapsed()
    );
    owner.join().expect("no panic");
}

/// The caller is the UI thread: a program that hangs costs it one timeout,
/// not one for each format.
#[test]
#[ignore = "takes the clipboard of the X server in DISPLAY"]
fn a_hanging_program_is_waited_for_once() {
    let _turn = TURN.lock();
    let clipboard = clipboard();
    let owner = Peer::own(Vec::new(), Answer::Never);
    let (done, wait) = mpsc::channel();
    let started = Instant::now();
    std::thread::spawn(move || {
        done.send(clipboard.get_any(ClipboardKind::Clipboard).is_err())
            .ok();
    });
    let refused = wait.recv_timeout(LONG_TIMEOUT_DUR + Duration::from_secs(1));
    // Ends the owner, and the read with it should it still go on.
    Peer::new().take_clipboard();
    owner.join().expect("no panic");
    assert_eq!(refused, Ok(true), "after {:?}", started.elapsed());
}

/// Clipboard managers and a Wayland desktop's Xwayland ask the moment the
/// clipboard changes hands, and never again.
#[test]
#[ignore = "takes the clipboard of the X server in DISPLAY"]
fn who_asks_at_once_gets_what_was_just_copied() {
    let _turn = TURN.lock();
    let clipboard = clipboard();
    let (ready, wait) = mpsc::channel();
    let (told, answers) = mpsc::channel();
    let ours = clipboard.inner.server.win_id;
    std::thread::spawn(move || {
        let peer = Peer::new();
        let conn = &peer.context.conn;
        conn.xfixes_query_version(5, 0)
            .expect("XFixes")
            .reply()
            .expect("XFixes");
        conn.xfixes_select_selection_input(
            peer.context.win_id,
            peer.atoms.CLIPBOARD,
            SelectionEventMask::SET_SELECTION_OWNER,
        )
        .expect("watched");
        conn.sync().expect("watched");
        ready.send(()).expect("waited for");
        loop {
            // No sleep: as fast as anybody can be.
            if let Event::XfixesSelectionNotify(event) = conn.wait_for_event().expect("event")
                && event.owner == ours
                && told.send(peer.fetch(peer.atoms.UTF8_STRING)).is_err()
            {
                return;
            }
        }
    });
    wait.recv().expect("watching");
    let other = Peer::new();
    let mut wrong = Vec::new();
    for round in 0..500 {
        other.take_clipboard();
        let copied = format!("copy {round}");
        clipboard
            .set_text(
                Cow::Borrowed(&copied),
                ClipboardKind::Clipboard,
                WaitConfig::None,
            )
            .expect("copied");
        let answer = answers
            .recv_timeout(Duration::from_secs(10))
            .expect("the watcher was told");
        if answer.as_deref() != Some(copied.as_bytes()) {
            wrong.push((
                round,
                answer.map(|bytes| String::from_utf8_lossy(&bytes).into_owned()),
            ));
        }
    }
    assert!(
        wrong.is_empty(),
        "{} of 500: {:?}",
        wrong.len(),
        wrong.first()
    );
}
