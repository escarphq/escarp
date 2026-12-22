// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import { findSettingsSection } from './sections.ts';

describe('findSettingsSection', () => {
	it('finds the section of a page and of its subpages', () => {
		expect(findSettingsSection('/settings/developer')?.route).toBe('/settings/developer');
		expect(findSettingsSection('/settings/developer/[bot]')?.route).toBe('/settings/developer');
		expect(findSettingsSection('/settings/sessions')?.route).toBe('/settings/sessions');
	});

	it('finds no section outside the settings', () => {
		expect(findSettingsSection('/settings')).toBeUndefined();
		expect(findSettingsSection('/settings/developerx')).toBeUndefined();
		expect(findSettingsSection(null)).toBeUndefined();
	});
});
