// SPDX-License-Identifier: AGPL-3.0-only

import { defineConfig } from '@inlang/paraglide-js';

export default defineConfig({
	outdir: './src/lib/paraglide',
	strategy: ['cookie', 'preferredLanguage', 'baseLocale'],
	cookieName: 'rhemon-locale',
	cookieSameSite: 'lax',
	cookieSecure: 'auto',
	emitTsDeclarations: true
});
