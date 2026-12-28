# system

Everything btop shows, in one panel: cpu, gpu, memory, disks, network and processes.

`HyprSlate.systemPanel(el, { system, vitals })` returns `{ system, focus() }`. `system` has the shape of `HyprSlate.demoSystem()`, which simulates it for previews.

| part | shows |
| --- | --- |
| cpu | 76 s of history, every thread with load and temperature, clock, package temperature, watts, load average, uptime, battery |
| gpu | 76 s of history, temperature, watts, vram, core and memory clock, fan, encoder, decoder, pcie in and out |
| memory | used, available, cached, free, swap, and history of used |
| disks | per mount: used, free, reads, writes, busy |
| network | interface, address, download up and upload down, speed, top speed and total of both |
| processes | pid, program, command, threads, user, memory, cpu; tree, per core, reverse, filter; for the selected one: state, time, parent, reads, writes, nice, signals |

- **Keys**, with the process list focused: ↑↓ or j k move, ←→ or h l change the sort column, g G jump to the ends, f or / filter, e tree, c per core, r reverse, t terminate, shift+k kill. As in btop with vim keys, kill moves to shift.
- **Terminate and kill ask once:** the button says `sure?` for 2.5 s, press again to do it.
- One panel cut by slits, never boxes in a box. Graphs are dot matrices, one column a second. A column or a meter from 90% turns `red`.
- Values update once a second and do not animate.
- In the shell, read it from `/proc`, `/sys` and NVML, and only while the panel is on screen.

## In the shell

- `/proc`, `/sys/class/hwmon` and NVML. Read once per second, only while visible. Processes: read `/proc/*/stat` once per tick and sort in core, not in the view.
- `terminate` and `kill` act on the selected process and ask a second time, as in the reference.
- **Done when:** open, it costs under 2% of one core; closed, nothing.
