import { expect, test } from './fixtures'

test('follows the system until a choice is made, and keeps the choice after a reload', async ({
  page,
}) => {
  await page.emulateMedia({ colorScheme: 'dark' })
  await page.goto('/')
  const root = page.locator('html')
  const picker = page.getByRole('group', { name: 'Appearance' })
  await expect(picker.getByRole('radio', { name: 'System' })).toBeChecked()
  await expect(root).toHaveAttribute('data-appearance', 'dark')
  await page.emulateMedia({ colorScheme: 'light' })
  await expect(root).toHaveAttribute('data-appearance', 'light')

  await picker.getByRole('radio', { name: 'Dark' }).check()
  await expect(root).toHaveAttribute('data-appearance', 'dark')
  await page.reload()
  await expect(picker.getByRole('radio', { name: 'Dark' })).toBeChecked()
  await expect(root).toHaveAttribute('data-appearance', 'dark')

  await picker.getByRole('radio', { name: 'System' }).check()
  await page.reload()
  await expect(root).toHaveAttribute('data-appearance', 'light')
})

test('switches the page colours with the appearance', async ({ page }) => {
  await page.goto('/')
  const picker = page.getByRole('group', { name: 'Appearance' })
  const background = async () =>
    page.locator('body').evaluate(body => getComputedStyle(body).backgroundColor)
  await picker.getByRole('radio', { name: 'Light' }).check()
  const light = await background()
  await picker.getByRole('radio', { name: 'Dark' }).check()
  await expect.poll(background).not.toBe(light)
})
