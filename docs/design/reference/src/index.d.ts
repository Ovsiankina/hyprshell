// window.HyprSlate: plain JavaScript helpers. Types are documentation.
export interface Vitals { cpu: number; gpu: number; batt: number; ct: number; gt: number; thr: number; ghz: number; vram: number; watt: number; mem: number; swap: number; left: string; draw: number; top: string; topPct: number }
export interface Note { app: string; time?: string; title: string; body: string; urgent?: boolean; action?: string }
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

export function bar(el: HTMLElement, o?: { vitals?: Vitals; show?: VitalName[]; root?: HTMLElement; title?: string; path?: string; media?: string; weather?: string; pacman?: number; aur?: number; notes?: number; active?: number; occupied?: number[]; count?: number; onWorkspace?(n: number): void; onStatus?(): void; /** the recording cell was clicked */ onStop?(): void }): { title(app: string | null, path?: string): void; /** time of a running recording; null removes the cell */ rec(time: string | null): void; count(n: number, urgent?: boolean): void; surge(): void; pick(workspace: number, quiet?: boolean): void };
export function run(el: HTMLElement, o?: { root?: HTMLElement; windows?: Record<number, Win[]>; active?: number; count?: number; onWorkspace?(n: number): void; onRun?(app: { name: string }): void; onClose?(): void }): { ready(): void; setActive(n: number): void; type(text: string): void };
export function controlPanel(el: HTMLElement, o?: { root?: HTMLElement; vitals?: Vitals; notes?: Note[]; onClose?(): void; onColors?(): void; onWallpaper?(mode: "slate" | "swirl"): void; onCount?(n: number, urgent: boolean): void; onAction?(n: Note): void }): { notes(): Note[]; push(n: Note): void; remove(n: Note): void; quiet(): boolean; /** closes a little menu; false if none was open */ back(): boolean };
/** Notifications as they arrive. */
export function toasts(el: HTMLElement, o?: { root?: HTMLElement; max?: number; life?: number; onOpen?(n: Note): void; onAction?(n: Note): void; onDismiss?(n: Note): void }): { push(n: Note): void; clear(): void };
export function tile(label: string, o: { icon?: string; state?: string; on?: boolean; extra?: HTMLElement; onChange?(on: boolean): void; menu?(): void; act?(): void }): HTMLElement & { set(on: boolean): void; state(s: string): void };
export function agenda(): HTMLElement;
export function colorPanel(el: HTMLElement, o?: { root?: HTMLElement; onBack?(): void; onClose?(): void }): { pick(k: "swirl" | "ink" | "accent"): void };
export function askPanel(el: HTMLElement, o?: { root?: HTMLElement; vitals?: Vitals; notes?(): Note[]; onClose?(): void }): { say(text: string): void; focus(): void };
export function quitMenu(el: HTMLElement, o?: { root?: HTMLElement; onClose?(): void }): { focus(): void };
export function wallpaper(el: HTMLElement, o?: { root?: HTMLElement; x?: number; width?: number; mode?: "slate" | "swirl" }): { mode(m: "slate" | "swirl"): void };

export function vitals(host: HTMLElement, V: Vitals, o?: { show?: VitalName[]; pops?: HTMLElement; bar?: HTMLElement }): void;
export function trace(canvas: HTMLCanvasElement, o?: { value?: number | (() => number); mode?: "load" | "battery"; cols?: number; rows?: number; pitch?: number }): { draw(): void };
export function levelOf(mode: "load" | "battery", v: number): string;
export function workspaces(nav: HTMLElement, o?: { count?: number; active?: number; occupied?: number[]; onChange?(n: number): void }): { pick(n: number, quiet?: boolean): void };
export function toggle(label: string, o: { on?: boolean; state?: string; onChange?(on: boolean): void }): HTMLButtonElement;
export function choice(label: string, o: { options: string[]; index?: number; onChange?(value: string, index: number): void }): HTMLButtonElement;
export function slider(label: string, o: { value: number; steps?: number; /** width of the dashes; puts the value on the right */ w?: number; format?(v: number): string; onChange?(v: number): void }): HTMLElement;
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
export function gameMenu(el: HTMLElement, o?: { root?: HTMLElement; vitals?: Vitals; system?: System; onClose?(): void; onCapture?(kind: "snip" | "record", where: "area" | "screen"): void }): { open(): void; close(): void; isOpen(): boolean; system: System };
export interface SnipBox { x: number; y: number; w: number; h: number; name?: string }
/** Pick a part of the screen. targets defaults to what is on the page; z orders surfaces, kids are the boxes inside one. */
export function snip(el: HTMLElement, o?: { root?: HTMLElement; targets?(): (SnipBox & { z: number; kids: SnipBox[] })[]; tip?: number; onShot?(b: SnipBox, how: "copy" | "edit"): void; onRecord?(b: SnipBox): void; onTime?(t: string | null): void; onStop?(b: SnipBox, t: string): void }): { open(kind?: "snip" | "record", at?: [number, number]): void; close(): void; stop(): void; state(): "" | "pick" | "rec"; size(b: SnipBox): string };
export function icon(name: "bell" | "wired" | "bluetooth" | "cloud" | "note" | "scissors" | "camera" | "pin" | "speaker" | "cup" | "mic" | "contrast" | "moon" | "quiet" | "next" | "prev" | "down"): string;
export function clock(el: HTMLElement, mode?: "long" | "short" | "dots"): void;
export function contrast(a: Hex, b: Hex): number;
export function demoVitals(): Vitals;
