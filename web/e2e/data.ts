import type { InvalidUnit, UnitRow } from '../src/api/schema'

/** The units that every test starts from. */
export function units(): UnitRow[] {
  return [
    {
      id: 'notes',
      name: 'Notes',
      systemd_name: 'notes.service',
      path: '/home/u/.config/systemd/user/notes.service',
      web: true,
      port: 8338,
      health_path: '/health',
      enabled: true,
      active_state: 'active',
      sub_state: 'running',
      pid: 4242,
      health: 'healthy',
    },
    {
      id: 'tick',
      name: 'Tick',
      systemd_name: 'tick.timer',
      path: '/home/u/.config/systemd/user/a/very/long/directory/name/that/does/not/fit/tick.timer',
      web: false,
      port: null,
      health_path: null,
      enabled: false,
      active_state: 'inactive',
      sub_state: 'dead',
      pid: null,
      health: 'inactive',
    },
  ]
}

export function invalid(): InvalidUnit[] {
  return [
    {
      unit: 'bad.service',
      path: '/home/u/.config/systemd/user/bad.service',
      reason: 'Web=yes requires a PORT= in Environment=',
    },
  ]
}
