// SPDX-License-Identifier: AGPL-3.0-only

import type { Component } from 'svelte';
import { openPage } from '#lib/testing/page-harness.ts';
import ConsoleFrame from './console-frame.fixture.svelte';

export function openConsolePage<ContentProps extends Record<string, unknown>>(
	width: number,
	Content: Component<ContentProps>,
	contentProps: ContentProps
): Promise<void> {
	return openPage(width, ConsoleFrame, { Content, contentProps });
}
