# fake-pedals

Play GrandOrgue's pedal division from left-hand chords on an M-Audio Keystation.
The same Rust process handles General 1 and 2. It waits for ALSA MIDI events
and reconnects when you plug the keyboard back in.

## Install or update

Linux x86_64 or ARM64 with ALSA MIDI and `libasound`:

```sh
curl -fsSL https://raw.githubusercontent.com/dommcdev/fake-pedals/main/install.sh | bash
```

The installer downloads a compiled binary to `~/.local/bin/fake-pedals`.
Once installed, it works offline. Set `PREFIX` to change the install prefix
or `FAKE_PEDALS_VERSION` to select a release such as `v0.1.0`.
To uninstall, replace `| bash` with `| bash -s -- --uninstall`.

## GrandOrgue setup

Start `~/.local/bin/fake-pedals` before opening GrandOrgue so it sees both
virtual inputs. Keep the Keystation connected to the manuals as usual.

| ALSA input | MIDI channel | Map to |
| --- | --- | --- |
| Virtual Bass Pedals | 2 | Pedal division, no transpose |
| Piston Toggle | 1 | Note 1 → General 1, note 2 → General 2 |

Only keys below middle C (MIDI 60) affect the bass. The helper recognizes
major, minor and diminished triads and common seventh chords in any inversion.
It picks the root closest to the lowest held key within C2–F4. For example,
B2–E3–G3 produces E3. Unrecognized chords fall back to the lowest key after
a short delay to let your fingers settle.

The sustain pedal selects General 2 when pressed and General 1 when released.
The top key (MIDI 96) toggles between them. Exclude it from the manual mapping.
Transport notes 93 and 94 keep the toggle in sync if mapped to Generals 1 and 2.
Press Ctrl+C to release the bass and stop the helper.

## Development

Install stable Rust, `pkg-config` and the ALSA development headers
(`libasound2-dev` on Debian/Ubuntu). Run `cargo test --locked` and
`cargo build --release --locked`. Publishing a GitHub release builds and
attaches both Linux binaries.
