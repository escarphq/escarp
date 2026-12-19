// SPDX-License-Identifier: AGPL-3.0-only

import { defineParams } from '@sveltejs/kit/params';
import { baseLocale, isLocale } from '#lib/paraglide/runtime.js';

export const params = defineParams({
	help_language: (segment) => (isLocale(segment) && segment !== baseLocale ? segment : undefined)
});
