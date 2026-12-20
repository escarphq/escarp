// SPDX-License-Identifier: AGPL-3.0-only

import type { Reroute } from '@sveltejs/kit/hooks';
import { RHEMON_STUDIO_ENABLED } from '$app/env/public';
import { isStudioPath } from '#lib/features/studio/studio-route.ts';

const DISABLED_STUDIO_PATH = '/studio-disabled';

export const reroute: Reroute = ({ url }) => {
	if (!RHEMON_STUDIO_ENABLED && isStudioPath(url.pathname)) return DISABLED_STUDIO_PATH;
};
