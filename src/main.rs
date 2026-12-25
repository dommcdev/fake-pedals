mod pedals;

use alsa::poll::{self, Descriptors};
use alsa::seq::*;
use pedals::Pedals;
use signal_hook::{
    consts::{SIGINT, SIGTERM},
    low_level::pipe,
};
use std::{
    os::{fd::AsRawFd, unix::net::UnixStream},
    time::Instant,
};

fn subscribe(seq: &Seq, source: Addr, dest: Addr) -> alsa::Result<()> {
    let sub = PortSubscribe::empty()?;
    sub.set_sender(source);
    sub.set_dest(dest);
    seq.subscribe_port(&sub)
}

fn keyboard(seq: &Seq, dest: Addr, transport: bool) -> Option<Addr> {
    for client in ClientIter::new(seq) {
        for port in PortIter::new(seq, client.get_client()) {
            let name = port.get_name().unwrap_or_default();
            if name.contains("Keystation")
                && name.contains("Transport") == transport
                && port.get_capability().contains(PortCap::SUBS_READ)
            {
                match subscribe(seq, port.addr(), dest) {
                    Ok(()) => return Some(port.addr()),
                    Err(err) => eprintln!("Cannot connect to {name}: {err}"),
                }
            }
        }
    }
    None
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let (stop, notify) = UnixStream::pair()?;
    pipe::register(SIGINT, notify.try_clone()?)?;
    pipe::register(SIGTERM, notify)?;

    let seq = Seq::open(None, None, true)?;
    // GrandOrgue's saved device regex includes the old Python client's name.
    seq.set_client_name(c"RtMidiOut Client")?;
    let output = |name| {
        seq.create_simple_port(
            name,
            PortCap::READ | PortCap::SUBS_READ,
            PortType::MIDI_GENERIC | PortType::APPLICATION,
        )
    };
    let bass = output(c"Virtual Bass Pedals")?;
    let piston = output(c"Piston Toggle")?;
    let dest = Addr {
        client: seq.client_id()?,
        port: seq.create_simple_port(
            c"Pedal input",
            PortCap::WRITE | PortCap::NO_EXPORT,
            PortType::APPLICATION,
        )?,
    };
    subscribe(&seq, Addr::system_announce(), dest)?;
    let mut source = keyboard(&seq, dest, false);
    let mut transport = keyboard(&seq, dest, true);
    let mut general = 0;
    let mut sustain = None;
    let mut input = seq.input();
    let mut fds = (&seq, Some(alsa::Direction::Capture)).get()?;
    fds.push(poll::pollfd {
        fd: stop.as_raw_fd(),
        events: poll::Flags::IN.bits(),
        revents: 0,
    });

    let send = |output, channel, note, velocity| {
        let data = EvNote {
            channel,
            note,
            velocity,
            ..Default::default()
        };
        let mut event = Event::new(
            if velocity > 0 {
                EventType::Noteon
            } else {
                EventType::Noteoff
            },
            &data,
        );
        event.set_source(output);
        event.set_subs();
        event.set_direct();
        seq.event_output_direct(&mut event)
    };
    let mut pedals = Pedals::default();
    loop {
        let timeout = pedals.timeout(Instant::now());
        if let Err(err) = poll::poll(&mut fds, timeout) {
            if std::io::Error::from_raw_os_error(err.errno().abs()).kind()
                == std::io::ErrorKind::Interrupted
            {
                continue;
            }
            return Err(err.into());
        }
        if fds.last().unwrap().revents != 0 {
            if let Some(note) = pedals.playing {
                send(bass, 1, note, 0)?;
            }
            return Ok(());
        }
        while input.event_input_pending(true)? > 0 {
            let event = input.event_input()?;
            match event.get_type() {
                EventType::PortStart => {
                    if source.is_none() {
                        source = keyboard(&seq, dest, false);
                    }
                    if transport.is_none() {
                        transport = keyboard(&seq, dest, true);
                    }
                    continue;
                }
                EventType::PortExit => {
                    let addr = event.get_data::<Addr>();
                    if addr == source {
                        pedals.clear();
                        sustain = None;
                        source = None;
                    }
                    if addr == transport {
                        transport = None;
                    }
                    continue;
                }
                EventType::Controller if Some(event.get_source()) == source => {
                    let ctrl = event.get_data::<EvCtrl>().unwrap();
                    if matches!(ctrl.param, 120 | 123) {
                        pedals.clear();
                    }
                    let down = ctrl.value >= 64;
                    if ctrl.param != 64 || sustain == Some(down) {
                        continue;
                    }
                    sustain = Some(down);
                    general = if down { 2 } else { 1 };
                }
                EventType::Noteon | EventType::Noteoff => {
                    let data = event.get_data::<EvNote>().unwrap();
                    let down = event.get_type() == EventType::Noteon && data.velocity > 0;
                    if Some(event.get_source()) == transport {
                        if down && matches!(data.note, 93 | 94) {
                            general = data.note - 92;
                        }
                        continue;
                    }
                    if data.note != 96 {
                        pedals.key(data.note, down, Instant::now());
                        continue;
                    }
                    if !down {
                        continue;
                    }
                    general = if general == 1 { 2 } else { 1 };
                }
                _ => continue,
            }
            send(piston, 0, general, 127)?;
            send(piston, 0, general, 0)?;
        }
        let old = pedals.playing;
        pedals.settle(Instant::now());
        if pedals.playing != old {
            if let Some(note) = old {
                send(bass, 1, note, 0)?;
            }
            if let Some(note) = pedals.playing {
                send(bass, 1, note, 64)?;
            }
        }
    }
}
