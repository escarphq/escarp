// SPDX-License-Identifier: AGPL-3.0-only

import { m } from '#lib/paraglide/messages.js';

interface Pattern {
	name: string;
	pattern: RegExp;
}

const BROWSERS: readonly Pattern[] = [
	{ name: 'Edge', pattern: /Edg(?:e|A|iOS)?\// },
	{ name: 'Opera', pattern: /OPR\/|Opera/ },
	{ name: 'Samsung Internet', pattern: /SamsungBrowser\// },
	{ name: 'Firefox', pattern: /Firefox\/|FxiOS\// },
	{ name: 'Chrome', pattern: /Chrome\/|CriOS\// },
	{ name: 'Safari', pattern: /Version\/[\d.]+.*Safari\// }
];

const PLATFORMS: readonly Pattern[] = [
	{ name: 'iPhone', pattern: /iPhone/ },
	{ name: 'iPad', pattern: /iPad/ },
	{ name: 'Android', pattern: /Android/ },
	{ name: 'ChromeOS', pattern: /CrOS/ },
	{ name: 'Windows', pattern: /Windows/ },
	{ name: 'macOS', pattern: /Macintosh|Mac OS X/ },
	{ name: 'Linux', pattern: /Linux/ }
];

export function describeUserAgent(userAgent: string | null): string {
	if (userAgent === null) return m.settings_sessions_device_unknown();
	const browser = BROWSERS.find(({ pattern }) => pattern.test(userAgent))?.name;
	const platform = PLATFORMS.find(({ pattern }) => pattern.test(userAgent))?.name;
	if (browser && platform) return m.settings_sessions_device({ browser, platform });
	return browser ?? platform ?? m.settings_sessions_device_unknown();
}
