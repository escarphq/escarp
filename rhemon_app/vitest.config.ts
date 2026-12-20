// SPDX-License-Identifier: AGPL-3.0-only

import { playwright } from '@vitest/browser-playwright';
import { configDefaults, defineConfig } from 'vitest/config';

const APP_CONFIG = './vite.config.ts';
const BROWSER_TESTS = 'src/**/*.browser.test.ts';

export default defineConfig({
	test: {
		projects: [
			{
				extends: APP_CONFIG,
				test: {
					name: 'unit',
					exclude: [...configDefaults.exclude, BROWSER_TESTS]
				}
			},
			{
				extends: APP_CONFIG,
				test: {
					name: 'browser',
					include: [BROWSER_TESTS],
					setupFiles: ['src/lib/testing/public-environment.ts'],
					browser: {
						enabled: true,
						headless: true,
						provider: playwright({ launchOptions: { args: ['--disable-lcd-text'] } }),
						instances: [{ browser: 'chromium' }],
						screenshotFailures: false
					}
				}
			}
		]
	}
});
