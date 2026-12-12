export interface Notice {
  message: string;
  count: number;
  key: string;
}
export class Notices {
  private timer: ReturnType<typeof setTimeout> | undefined;
  private last = new Map<string, string>();
  current: Notice | null = null;
  constructor(
    private changed: (value: Notice | null) => void,
    private ttl = 4500,
  ) {}
  push(key: string, message: string) {
    if (this.current?.key === key && this.current.message === message) {
      this.current = { ...this.current, count: this.current.count + 1 };
      this.changed(this.current);
      return;
    }
    if (this.last.get(key) === message) return;
    this.last.set(key, message);
    this.dismiss();
    this.current = { key, message, count: 1 };
    this.changed(this.current);
    this.timer = setTimeout(() => this.dismiss(), this.ttl);
  }
  clear(key: string) {
    this.last.delete(key);
    if (this.current?.key === key) this.dismiss();
  }
  dismiss() {
    clearTimeout(this.timer);
    this.timer = undefined;
    this.current = null;
    this.changed(null);
  }
  dispose() {
    this.dismiss();
    this.last.clear();
  }
}
