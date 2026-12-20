// The two VMs of `tests/vm/` as a test on the host sees them (Taiga #1106): each VM's claudia, reached through an SSH
// tunnel to the port it serves its page on, and the private network between the VMs, which a test cuts and mends.
//
// Each claudia answers only requests for its own address, `127.0.0.1:<its port>` (D3101), so each tunnel listens on the
// host at the port the VM's claudia serves on: 8765 for A, 8775 for B. The test neither starts nor stops these
// claudias; the VMs' service does (`tests/vm/provision/system.sh`).
import { spawn, execFile, type ChildProcess } from 'node:child_process'
import { once } from 'node:events'
import { createServer } from 'node:net'
import { join } from 'node:path'
import { promisify } from 'node:util'
import { ROOT } from './devices.js'

const run = promisify(execFile)

/** The VM's own address on the private network, as `tests/vm/Vagrantfile` gives it. */
const ADDRESS = { a: '192.168.56.11', b: '192.168.56.12' } as const
/** The script in each VM that cuts and mends, read from the checkout the VM shares read only. */
const NETWORK_SCRIPT = '/claudia-checkout/tests/vm/provision/network.sh'
/** How long a tunnel may take to reach its claudia, and one read of its page through it. */
const TUNNEL_MS = 30_000
const READ_MS = 5_000

type VmName = keyof typeof ADDRESS

/** One VM's claudia, as the windows of a test reach it from the host. */
export class VmDevice {
  constructor(
    /** The VM, as Vagrant and `vms.sh` name it. */
    readonly vm: VmName,
    /** Whose device it is: the VM's claudia says so as its author (`--author-name`), and the start page asks it. */
    readonly author: string,
    /** The port the VM's claudia serves its page on, inside the VM and at the host's end of the tunnel. */
    readonly port: number,
  ) {}

  /** The name a failing test gives the device. */
  get name(): string {
    return `vm ${this.vm}`
  }

  /** The address of its page, at the host's end of the tunnel. */
  get url(): string {
    return `http://127.0.0.1:${String(this.port)}`
  }
}

/** The two VMs: Ana's claudia in A and Ben's in B, each through a tunnel, and the network between them. */
export class Vms {
  readonly ana = new VmDevice('a', 'Ana', 8765)
  readonly ben = new VmDevice('b', 'Ben', 8775)
  private readonly tunnels: Tunnel[] = []

  /** The VMs as the SSH settings in the file `sshConfig` reach them, which `vagrant ssh-config a b` wrote. */
  constructor(private readonly sshConfig: string) {}

  /** The VMs named by `$CLAUDIA_VMS_SSH_CONFIG`, which `vms.sh check` sets. */
  static fromEnvironment(): Vms {
    const sshConfig = process.env.CLAUDIA_VMS_SSH_CONFIG
    if (!sshConfig) throw new Error('no $CLAUDIA_VMS_SSH_CONFIG: run this check with `tests/vm/vms.sh check`')
    return new Vms(sshConfig)
  }

  /** Opens a tunnel to each VM's page and returns once both pages answer through them. Fails when a port is taken on
   *  the host, as by a claudia of the host's own, which the test would otherwise drive in the VM's place. */
  async open(): Promise<void> {
    for (const device of [this.ana, this.ben]) {
      await portIsFree(device.port)
      const tunnel = new Tunnel(device, this.sshOptions())
      this.tunnels.push(tunnel)
      await tunnel.answers()
    }
  }

  /** Closes the tunnels. */
  async close(): Promise<void> {
    await Promise.all(this.tunnels.splice(0).map((tunnel) => tunnel.close()))
  }

  /** Gives B the document `doc` that A has, as `vms.sh copy-doc` does: both claudias are stopped, A's file is copied to
   *  B's data folder, and both start again; returns once both pages answer again through the tunnels. A's claudia
   *  closes the document cleanly when it stops, so what was typed in it is in the file. */
  async copyDocument(doc: string): Promise<void> {
    if (this.tunnels.length === 0) throw new Error('the tunnels were never opened')
    await run(join(ROOT, 'tests', 'vm', 'vms.sh'), ['copy-doc', doc])
    for (const tunnel of this.tunnels) await tunnel.answers()
  }

  /** Drops all traffic between the two VMs, in both at once; returns once both drop it. */
  async cut(): Promise<void> {
    await Promise.all([this.inVm('a', `sudo bash ${NETWORK_SCRIPT} cut ${ADDRESS.b}`), this.inVm('b', `sudo bash ${NETWORK_SCRIPT} cut ${ADDRESS.a}`)])
  }

  /** Lets the traffic between the two VMs through again, in both at once. */
  async mend(): Promise<void> {
    await Promise.all([this.inVm('a', `sudo bash ${NETWORK_SCRIPT} mend`), this.inVm('b', `sudo bash ${NETWORK_SCRIPT} mend`)])
  }

  private async inVm(vm: VmName, command: string): Promise<void> {
    await run('ssh', [...this.sshOptions(), vm, command])
  }

  private sshOptions(): string[] {
    return ['-F', this.sshConfig, '-o', 'LogLevel=error', '-o', 'BatchMode=yes']
  }
}

/** An SSH tunnel from the host's port to the same port in a VM, where its claudia serves its page. */
class Tunnel {
  private readonly ssh: ChildProcess
  /** What ssh said, and why it could not start, if it could not. */
  private said = ''

  constructor(
    private readonly device: VmDevice,
    sshOptions: string[],
  ) {
    const forward = `127.0.0.1:${String(device.port)}:127.0.0.1:${String(device.port)}`
    const line = [...sshOptions, '-N', '-o', 'ExitOnForwardFailure=yes', '-L', forward, device.vm]
    this.ssh = spawn('ssh', line, { stdio: ['ignore', 'ignore', 'pipe'] })
    this.ssh.stderr?.setEncoding('utf8')
    this.ssh.stderr?.on('data', (chunk: string) => (this.said += chunk))
    this.ssh.once('error', (error) => (this.said += String(error)))
  }

  private get ended(): boolean {
    return this.ssh.exitCode !== null || this.ssh.signalCode !== null || this.ssh.pid === undefined
  }

  /** Waits until the device's page answers through the tunnel; fails with what ssh said when the tunnel ends first. */
  async answers(): Promise<void> {
    const until = Date.now() + TUNNEL_MS
    while (Date.now() < until) {
      if (this.ended) throw new Error(`the tunnel to ${this.device.name} ended: ${this.said.trim()}`)
      try {
        if ((await fetch(this.device.url, { signal: AbortSignal.timeout(READ_MS) })).ok) return
      } catch {
        // Not yet: ssh is still connecting, or the VM's claudia is still starting.
      }
      await new Promise((later) => setTimeout(later, 250))
    }
    throw new Error(`${this.device.name}'s page did not answer at ${this.device.url} within ${String(TUNNEL_MS)} ms: ${this.said.trim()}`)
  }

  async close(): Promise<void> {
    if (this.ended) return
    const exited = once(this.ssh, 'exit')
    this.ssh.kill()
    await exited
  }
}

/** Fails when something on the host listens on `port` already. */
async function portIsFree(port: number): Promise<void> {
  const server = createServer()
  try {
    server.listen(port, '127.0.0.1')
    await once(server, 'listening')
  } catch (error) {
    throw new Error(`port ${String(port)} is taken on the host, as by a claudia of its own: stop it and run the check again`, { cause: error })
  }
  server.close()
  await once(server, 'close')
}
