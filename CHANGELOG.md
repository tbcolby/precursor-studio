# Changes

## 0.2.0: Hear it right

- **A limiter that can't crackle.** It sees two milliseconds ahead and turns the whole mix down before a peak arrives, in a straight line, then lets go slowly. The old one bent the loudest waves instead, and that could be heard.
- **The mixer** has a row for the whole mix: Loud, Low, High and Volume, and shows how many decibels are held back. The volume belongs to the device and is remembered.
- **`b` on the mixer balances the tracks.** Studio listens while you play and sets the eight levels so that they sit as far apart as in a good mix. `,` puts them back.
- **`v` on the mixer** lets only one track be heard, and brings the others back.
- **Sound check** (`c` on the mixer) plays four tones and then everything at once, and shows how the sound gets out: blocks ready, whether it ran out, how much of the time is used, samples a second.
- **Keys are heard sooner.** Three blocks of sound wait instead of six, so 0.13 seconds instead of 0.22. If something holds Studio up it keeps more ready, and goes back to less when it has been calm.
- The meters show loudness as ears take it.
- Songs from 0.1.0 open as they are. They sound a little cleaner where they were loudest.

## 0.1.0: Studio

- Eight tracks, 16 steps, five machines, 26 sounds, songs of up to 48 rows, a mixer, a stage with eight performers, undo, and six songs.
