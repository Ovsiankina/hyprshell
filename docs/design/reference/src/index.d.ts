// window.HyprSlate: plain JavaScript helpers. Types are documentation.
export interface Vitals { cpu: number; gpu: number; batt: number; ct: number; gt: number; thr: number; ghz: number; vram: number; watt: number; mem: number; swap: number; left: string; draw: number; top: string; topPct: number }
export interface Note { app: string; time?: string; title: string; body: string; urgent?: boolean; action?: string; /** more than one answer, next to each other */ actions?: string[]; onAction?(n: Note, word: string): void; /** title on red: only the last battery warning */ critical?: boolean; /** no cross */ firm?: boolean; /** drawn between title and text */ extra?: HTMLElement }
/** x, y, w, h are fractions of the workspace. */
export interface Win { app: string; x: number; y: number; w: number; h: number }
export type VitalName = "cpu" | "gpu" | "temp" | "bat";
export type SwirlMode = "panel" | "screen" | "still";
type Hex = string;

export const theme: {
  readonly mode: "day" | "night"; setMode(m: "day" | "night"): void;
  get(k: "swirl"): Hex[]; get(k: "ink" | "accent"): Hex;
  set(k: "swirl", v: [Hex, Hex, Hex, Hex]): void; set(k: "ink" | "accent", v: Hex): void;
  /** true when the user changed it */ custom(k: "swirl" | "ink" | "accent"): boolean;
  /** without k: everything */ revert(k?: "swirl" | "ink" | "accent"): void;
  on(f: (t: typeof theme) => void | false): void; load(): void; toml(): string;
};
/** Opens or closes any surface. Input works from the first frame. */
export function show(el: HTMLElement, open: boolean, o?: { swap?: boolean }): void;
export function isOpen(el: HTMLElement): boolean;

export interface SwirlOptions { screen?: HTMLElement; panel?: HTMLElement; eye?: [number, number]; seed?: number; speed?: number; scale?: number; contrast?: number; band?: number; twist?: number; turn?: number; inks?: [string, string, string, string] }
export function swirl(canvas: HTMLCanvasElement, o?: SwirlOptions): { /** speeds the paint up for a moment */ surge(n?: number): void; pause(p?: boolean): void; set(o: SwirlOptions): void; stop(): void };
export function swirlMode(m?: SwirlMode): SwirlMode;

export function bar(el: HTMLElement, o?: { vitals?: Vitals; show?: VitalName[]; root?: HTMLElement; title?: string; path?: string; player?: Player; weather?: Weather; layouts?: string[]; /** true keeps the bar up under autohide */ held?(): boolean; tray?: TrayItem[]; pacman?: number; aur?: number; notes?: number; active?: number; occupied?: number[]; count?: number; onWorkspace?(n: number): void; onStatus?(): void; /** the recording cell was clicked */ onStop?(): void; /** scrolling: delta is ±0.05 */ onLevel?(kind: "light" | "volume", delta: number, at: "left" | "right"): void; onLayout?(name: string): void; onTimer?(): void; onActivate?(program: string): void; /** autohide showed or hid it */ onShown?(v: boolean): void }): { title(app: string | null, path?: string): void; /** time of a running recording; null removes the cell */ rec(time: string | null): void; count(n: number, urgent?: boolean): void; surge(): void; quiet(on: boolean): void; /** takes the next layout */ layout(): void; autohide(on: boolean): void; pick(workspace: number, quiet?: boolean): void };
export function run(el: HTMLElement, o?: { root?: HTMLElement; windows?: Record<number, Win[]>; active?: number; count?: number; onWorkspace?(n: number): void; onRun?(app: { name: string }): void; onClose?(): void }): { ready(): void; setActive(n: number): void; type(text: string): void };
export function controlPanel(el: HTMLElement, o?: { root?: HTMLElement; vitals?: Vitals; notes?: Note[]; onClose?(): void; onColors?(): void; /** which tab of the agenda is open; null folds it */ agenda?: AgendaTab | null; onWallpaper?(): void; onKeyboard?(): void; onPower?(p: PowerProfile, quiet?: boolean): void; onGame?(on: boolean, parts: { paint: boolean; effects: boolean; quiet: boolean; perf: boolean; bar: boolean }): void; onFlash?(f: { on: boolean; strength: number; always: boolean }, show?: boolean): void; onBar?(hides: boolean): void; onQuiet?(on: boolean): void; onCount?(n: number, urgent: boolean): void; onAction?(n: Note): void }): { notes(): Note[]; push(n: Note): void; remove(n: Note): void; quiet(): boolean; /** closes a little menu; false if none was open */ back(): boolean; level(k: "light" | "volume", v: number): void; get(k: "light" | "volume"): number; power(p: PowerProfile, quiet?: boolean): void; game(on: boolean): void; inGame(): boolean; bar(hides: boolean): void; wallpaper(name: string): void; agenda: AgendaElement };
export type PowerProfile = "saver" | "balanced" | "performance";
/** Notifications as they arrive. */
export function toasts(el: HTMLElement, o?: { root?: HTMLElement; max?: number; life?: number; onOpen?(n: Note): void; onAction?(n: Note): void; onDismiss?(n: Note): void }): { push(n: Note): { drop(): void; body(text: string): void }; clear(): void };
export function tile(label: string, o: { icon?: string; state?: string; on?: boolean; extra?: HTMLElement; onChange?(on: boolean): void; menu?(): void; act?(): void }): HTMLElement & { set(on: boolean): void; state(s: string): void };
export type AgendaTab = "days" | "to do" | "timer";
export type AgendaElement = HTMLElement & { show(tab: AgendaTab): void; isFolded(): boolean };
export function agenda(o?: { open?: AgendaTab | null; onFold?(folded: boolean): void }): AgendaElement;
/** One timer for the whole shell. */
export const timer: { kind: "pomodoro" | "stopwatch"; readonly live: boolean; readonly name: string; readonly text: string; running: boolean; over: boolean; toggle(): void; skip(): void; reset(): void; lap(): void; use(kind: "pomodoro" | "stopwatch"): void; pace(rhythm: "25 / 5" | "50 / 10" | "15 / 3"): void; on(f: () => void | false): void; ends(f: (was: string, next: string, minutes: number) => void): void; /** previews only */ jump(seconds: number): void };
export function colorPanel(el: HTMLElement, o?: { root?: HTMLElement; /** the inks of the wallpaper, or null */ picture?(): Inks | null; onBack?(): void; onClose?(): void }): { pick(k: "swirl" | "ink" | "accent"): void; ready(): void; back(): boolean };
export function askPanel(el: HTMLElement, o?: { root?: HTMLElement; vitals?: Vitals; notes?(): Note[]; model?: string; /** no waiting, for previews */ instant?: boolean; onClose?(): void }): { say(text: string): void; focus(): void; back(): boolean; fresh(): void; open(menu: "chats" | "model" | "tools"): void };
/** Draws one answer. Every text is escaped. */
export function markdown(el: HTMLElement, text: string, o?: { onRun?(code: string): void }): void;
export type QuitName = "lock" | "sleep" | "hibernate" | "log out" | "restart" | "firmware" | "shut down";
export function quitMenu(el: HTMLElement, o?: { root?: HTMLElement; /** what is still running */ busy?: string; /** what this machine can do */ can?: QuitName[]; onClose?(): void; onPick?(name: QuitName): void }): { focus(): void; busy(name: string): void };
export interface Permit { app: string; from?: string; wants: string; id: string; as?: string }
export function permission(el: HTMLElement, o?: { root?: HTMLElement; tries?: number; check?(password: string, done: (ok: boolean) => void): void; onAnswer?(ok: boolean, r: Permit): void }): { ask(r: Permit): void; isOpen(): boolean; close(): void };
export function keyboard(el: HTMLElement, o?: { root?: HTMLElement; layout?: "ch fr" | "us"; onType?(text: string): void; onKey?(name: string, modifiers: string[]): void; onClose?(): void }): { layout(name: string): void; hold(modifier: "shift" | "ctrl" | "alt" | "altgr" | "super" | "caps" | "fn"): void; press(key: string): void };

export type LevelKind = "volume" | "light" | "mic" | "gamma" | "keyboard" | "layout" | "caps lock" | "charging" | "power" | "game mode" | "bar";
/** How a window of paint ends. */
export type Cut = "two" | "tally" | "slash" | "gap" | "ends" | "rake" | "arrow";
export const cuts: Cut[];
export function cut<T extends HTMLElement>(el: T, kind: Cut, to?: "right" | "left" | "up" | "down"): T;
/** The slider without its label and number: rows of small dots that grow together up to the value. */
export function grain(label: string, o?: { w?: number; rows?: number; /** from dot to dot, whole pixels */ p?: number; value?: number; steps?: number; /** loose dots that carry the gradient, in columns */ tail?: number; format?(v: number): string; onChange?(v: number): void }): HTMLElement & { set(v: number, quiet?: boolean): void; value(): number; mute(on: boolean): void };
/** The timer with its ring and buttons, as in the control menu and over the bar. pace adds the row with the rhythm. */
export function timerView(o?: { pace?: boolean }): HTMLElement;
export function levels(el: HTMLElement, o?: { life?: number }): { say(kind: LevelKind, value: number | boolean | string, o?: { muted?: boolean; set?(v: number): void }): void; hide(): void };
export interface Corner { name: string; act(): void; /** false refuses */ when?(): boolean }
export function corners(root: HTMLElement, o: { root?: HTMLElement; hold?: number; tl?: Corner; tr?: Corner; bl?: Corner; br?: Corner }): { off(v?: boolean): void };
export function battery(toasts: { push(n: Note): unknown }, V: Vitals, o?: { low?: number; empty?: number; /** no more not yet */ end?: number; wait?: number; last?: number; levels?: { say(kind: LevelKind, value: string | boolean): void }; onSaver?(): void; onHibernate?(): void; onTick?(seconds: number): void }): { low(): void; empty(final?: boolean): void; plug(on: boolean): void; watch(): void };
/** The shade over bright windows. brightness is 0 to 1. */
export function shade(el: HTMLElement, o?: { on?: boolean; strength?: number; always?: boolean }): { meet(brightness: number): void; set(o: { on?: boolean; strength?: number; always?: boolean }): void };

export interface Player { track: Track; at: number; playing: boolean; toggle(): void; next(): void; previous(): void; seek(at: number): void; on(f: () => void | false): void }
export function demoPlayer(list?: Track[]): Player;
export function mediaReadout(p: Player, root?: HTMLElement): HTMLElement;
/** hours: degrees and chance of rain (0 to 1) for the next 24 hours */
export interface Weather { now: number; feels: number; sky: string; icon: string; when: string; rows: [string, string][] }
export function demoWeather(): Weather;
export function weatherReadout(w: Weather): HTMLElement;
/** n name, i icon, s what it says, m its menu, ask wants attention, off only in the list */
export interface TrayItem { n: string; i: string; s: string; m: string[]; ask?: boolean; off?: boolean }
export function tray(cell: HTMLElement, o?: { items?: TrayItem[]; pops?: HTMLElement; bar?: HTMLElement; onActivate?(name: string): void }): { /** without a name: the whole list */ open(name?: string): void };

export interface Inks { swirl: [Hex, Hex, Hex, Hex]; accent: Hex }
/** The inks of a picture. */
export function inksOf(img: CanvasImageSource): Inks;
export function wallpaperMenu(el: HTMLElement, o?: { root?: HTMLElement; used?: string; onUse?(mode: WallMode, picture?: WallPicture): void; onClose?(): void }): { ready(): void; random(): void; used(): { name: string }; pick(name: string): void; colors(on: boolean): void; inks(): Inks | null };
/** The colors other programs get, and the text of the file each one reads. */
export function appColors(): Record<string, unknown>;
export function appFile(program: "gtk" | "qt" | "kitty" | "vscode"): string;
export function programs(el: HTMLElement, changed: () => void): void;
export function appWindows(el: HTMLElement): void;
export type LockInfo = "cpu" | "gpu" | "mem" | "temp" | "bat";
/** Seconds. Without a cover the player shows a piece of paint grown from seed. */
export interface Track { title: string; by?: string; length: number; at?: number; playing?: boolean; cover?: string; seed?: number }
/** left: tries left, when known. wait: seconds until the next try. */
export interface LockResult { ok?: boolean; left?: number; wait?: number }
/** The lockscreen. check gets what was typed and answers once. field: false is the second monitor: column, clock, readings, player, no button. */
export function lock(el: HTMLElement, o?: { root?: HTMLElement; uptime?: string; vitals?: Vitals; show?: LockInfo[]; media?: Track; field?: boolean; /** the day/night button, on by default */ mode?: boolean; onMode?(mode: "day" | "night"): void; check?(text: string, done: (r: LockResult) => void): void; onUnlock?(): void; onMedia?(what: "play" | "pause" | "previous" | "next" | "seek", at?: number): void }): { open(): void; close(): void; isOpen(): boolean; focus(): void; media(t: Track): void; /** a caption above the plate; "" removes it */ say(text: string): void };
/** The names of the password shapes. */
export const shapes: string[];
/** One shape as an SVG string, in accent-fill. */
export function shape(name: string, size?: number): string;
export type WallMode = "slate" | "swirl" | "picture";
/** fit column: the picture stands where the paint was */
export interface WallPicture { img: CanvasImageSource; name?: string; fit?: "screen" | "column" }
export function wallpaper(el: HTMLElement, o?: { root?: HTMLElement; x?: number; width?: number; mode?: "slate" | "swirl"; /** the last slat has landed */ onSet?(): void }): { mode(m: WallMode, picture?: WallPicture): void; readonly now: WallMode; readonly fit: "screen" | "column" };

export function vitals(host: HTMLElement, V: Vitals, o?: { show?: VitalName[]; pops?: HTMLElement; bar?: HTMLElement }): void;
export function trace(canvas: HTMLCanvasElement, o?: { value?: number | (() => number); mode?: "load" | "battery"; cols?: number; rows?: number; pitch?: number }): { draw(): void };
export function levelOf(mode: "load" | "battery", v: number): string;
export function workspaces(nav: HTMLElement, o?: { count?: number; active?: number; occupied?: number[]; onChange?(n: number): void }): { pick(n: number, quiet?: boolean): void };
export function toggle(label: string, o: { on?: boolean; state?: string; onChange?(on: boolean): void }): HTMLButtonElement;
export function choice(label: string, o: { options: string[]; index?: number; onChange?(value: string, index: number): void }): HTMLButtonElement;
export function slider(label: string, o: { value: number; steps?: number; /** width of the dots; puts the value on the right */ w?: number; format?(v: number): string; onChange?(v: number): void }): HTMLElement;
export function menu(host: HTMLElement, items: { name: string; sub?: string }[], o?: { onPick?(item: { name: string }): void }): { fill(items: { name: string; sub?: string }[]): void };
export function dots(host: HTMLElement, rows: string[], o?: { pitch?: number; color?: string }): HTMLElement;
export function digits(host: HTMLElement, text: string, o?: { pitch?: number }): HTMLElement;
export function mark(name: "brain" | "emblem" | "antenna", width: number): HTMLElement;
/** Plays the datamosh arrival of a mark after wait ms. */
export function mosh(mark: HTMLElement, wait?: number): void;
/** Breaks a mark up on the spot, from whatever it shows. */
export function unmosh(mark: HTMLElement, done?: () => void): void;
export interface Process { pid: number; name: string; cmd: string; th: number; user: string; mem: number; cpu: number; par: number; r: number; wr: number; nice: number; st: string }
/** Loads are 0 to 1, memory of a process in MB, disks and memory in GB, speeds in MB/s. */
export interface System { V: Vitals; thr: number[]; tt: number[]; load: [number, number, number]; up: number; cw: number; mem: { total: number; used: number; cached: number; free: number }; swap: { total: number; used: number }; gpu: { clk: number; mclk: number; enc: number; dec: number; rx: number; tx: number; fan: number }; disks: { m: string; t: number; u: number; r: number; w: number; b: number }[]; net: { dev: string; ip: string; d: number; u: number; dt: number; ut: number; dp: number; up: number }; procs: Process[]; subs: (() => void | false)[] }
export function demoSystem(V: Vitals): System;
export function systemPanel(el: HTMLElement, o?: { system?: System; vitals?: Vitals }): { system: System; focus(): void };
export function gameMenu(el: HTMLElement, o?: { root?: HTMLElement; vitals?: Vitals; system?: System; onClose?(): void; onCapture?(kind: "snip" | "record", where: "area" | "screen"): void }): { open(): void; close(): void; isOpen(): boolean; /** keeps a tool on the screen with the menu closed */ hold(tool: "crosshair" | "recorder" | "mixer" | "notes" | "system", on: boolean): void; system: System };
export interface SnipBox { x: number; y: number; w: number; h: number; name?: string }
/** Pick a part of the screen. targets defaults to what is on the page; z orders surfaces, kids are the boxes inside one. */
export function snip(el: HTMLElement, o?: { root?: HTMLElement; targets?(): (SnipBox & { z: number; kids: SnipBox[] })[]; tip?: number; onShot?(b: SnipBox, how: "copy" | "edit"): void; onRecord?(b: SnipBox): void; onTime?(t: string | null): void; onStop?(b: SnipBox, t: string): void }): { open(kind?: "snip" | "record", at?: [number, number]): void; close(): void; stop(): void; state(): "" | "pick" | "rec"; size(b: SnipBox): string };
export function icon(name: string): string;
export function clock(el: HTMLElement, mode?: "long" | "short" | "dots"): void;
export function contrast(a: Hex, b: Hex): number;
export function demoVitals(): Vitals;
