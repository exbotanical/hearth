import { expect, test } from './fixtures'

const POLL_INTERVAL_MS = 5000

test.beforeEach(async ({ page }) => {
  await page.clock.install()
  await page.goto('/')
  await expect(page.getByTestId('unit-grid')).toBeVisible()
})

test('renders a card per unit and the invalid units', async ({ page }) => {
  const notes = page.getByTestId('unit-notes')
  const tick = page.getByTestId('unit-tick')
  await expect(page.getByRole('heading', { level: 1 })).toHaveText('hearth')
  await expect(page.getByRole('article')).toHaveCount(2)
  await expect(notes.getByRole('heading')).toHaveText('Notes')
  await expect(notes.getByTestId('health')).toHaveText('Healthy')
  await expect(notes.getByTestId('pid')).toHaveText('4242')
  await expect(notes.getByTestId('port')).toHaveText('8338')
  await expect(tick.getByTestId('health')).toHaveText('Inactive')
  await expect(tick.getByTestId('path')).toHaveAttribute(
    'title',
    '/home/u/.config/systemd/user/a/very/long/directory/name/that/does/not/fit/tick.timer',
  )
  const invalid = page.getByTestId('invalid-units')
  await expect(invalid.getByRole('heading')).toHaveText('Invalid units')
  await expect(invalid.getByTestId('invalid-unit')).toContainText([
    'bad.service/home/u/.config/systemd/user/bad.serviceWeb=yes requires a PORT= in Environment=',
  ])
  await expect(invalid.getByRole('switch')).toHaveCount(0)
})

test('links to the web interface of web units only', async ({ page }) => {
  await expect(
    page.getByTestId('unit-notes').getByRole('link', { name: 'Open Notes' }),
  ).toHaveAttribute('href', '/notes/')
  await expect(page.getByTestId('unit-tick').getByRole('link')).toHaveCount(0)
})

test('toggling sends the setting as JSON and updates the card', async ({ page, api }) => {
  const toggle = page.getByRole('switch', { name: 'Tick enabled' })
  await expect(toggle).toHaveAttribute('aria-checked', 'false')
  await toggle.focus()
  await page.keyboard.press('Space')
  await expect(toggle).toHaveAttribute('aria-checked', 'true')
  await expect(page.getByTestId('unit-tick').getByTestId('health')).toHaveText('Healthy')
  await page.getByRole('switch', { name: 'Notes enabled' }).click()
  await expect(page.getByRole('switch', { name: 'Notes enabled' })).toHaveAttribute(
    'aria-checked',
    'false',
  )
  expect(api.toggles).toEqual([
    { id: 'tick', contentType: 'application/json', body: { enabled: true } },
    { id: 'notes', contentType: 'application/json', body: { enabled: false } },
  ])
})

test('polling picks up a changed state', async ({ page, api }) => {
  api.change('notes', { health: 'failed', active_state: 'failed', pid: null })
  await page.clock.runFor(POLL_INTERVAL_MS - 1000)
  await expect(page.getByTestId('unit-notes').getByTestId('health')).toHaveText('Healthy')
  await page.clock.runFor(1000)
  await expect(page.getByTestId('unit-notes').getByTestId('health')).toHaveText('Failed')
  await expect(page.getByTestId('unit-notes').getByTestId('pid')).toHaveText('–')
})

test('a failed request shows the banner and keeps the last units', async ({
  page,
  api,
}) => {
  api.failure = 500
  await page.clock.runFor(POLL_INTERVAL_MS)
  await expect(page.getByTestId('error-banner')).toBeVisible()
  await expect(page.getByRole('article')).toHaveCount(2)
  api.failure = null
  await page.clock.runFor(POLL_INTERVAL_MS)
  await expect(page.getByTestId('error-banner')).toHaveCount(0)
})

test('a failed toggle shows the banner and keeps the setting', async ({ page, api }) => {
  api.failure = 403
  await page.getByRole('switch', { name: 'Notes enabled' }).click()
  await expect(page.getByTestId('error-banner')).toBeVisible()
  await expect(page.getByRole('switch', { name: 'Notes enabled' })).toHaveAttribute(
    'aria-checked',
    'true',
  )
})
