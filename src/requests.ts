/** Commands are never dropped; one failure does not poison later work. */
export class CommandQueue {
  private tail: Promise<unknown> = Promise.resolve();
  enqueue<T>(work: () => Promise<T>): Promise<T> {
    const result = this.tail.then(work);
    this.tail = result.catch(() => undefined);
    return result;
  }
}
/** Tickets expire on newer requests, navigation, disconnect and unmount. */
export class Tickets {
  private versions = new Map<string, number>();
  private epoch = 0;
  begin(key: string) {
    const version = (this.versions.get(key) ?? 0) + 1;
    this.versions.set(key, version);
    const epoch = this.epoch;
    return () => epoch === this.epoch && this.versions.get(key) === version;
  }
  invalidate(key: string) {
    this.begin(key);
  }
  reset() {
    this.epoch++;
    this.versions.clear();
  }
}
