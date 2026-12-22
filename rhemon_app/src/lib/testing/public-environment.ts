// SPDX-License-Identifier: AGPL-3.0-only

import { vi } from 'vitest';

vi.mock('$app/env/public', () => ({
	RHEMON_TERMS_URL: undefined,
	RHEMON_PRIVACY_URL: undefined,
	RHEMON_LEGAL_NOTICE_URL: undefined,
	RHEMON_SOURCE_CODE_URL: undefined,
	RHEMON_STUDIO_ENABLED: false
}));
