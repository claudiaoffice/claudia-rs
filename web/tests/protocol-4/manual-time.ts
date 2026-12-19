// Time a test moves by hand (coding standards §2: no wall clock, no sleeps as synchronisation): every wait asked for is
// recorded, and ends only when the test lets it.
export class ManualTime {
  private pending: { ms: number; end: () => void }[] = []
  /** Every wait asked for, in order, in milliseconds. */
  asked: number[] = []

  readonly sleep = (ms: number): Promise<void> =>
    new Promise<void>((end) => {
      this.asked.push(ms)
      this.pending.push({ ms, end })
    })

  /** End the waits of `ms` that are pending, then let the promises that follow them run. */
  async pass(ms: number): Promise<void> {
    const ending = this.pending.filter((wait) => wait.ms === ms)
    this.pending = this.pending.filter((wait) => wait.ms !== ms)
    for (const wait of ending) wait.end()
    await flush()
  }
}

/** Let every promise that can settle now settle. */
export async function flush(): Promise<void> {
  for (let i = 0; i < 10; i++) await Promise.resolve()
}
