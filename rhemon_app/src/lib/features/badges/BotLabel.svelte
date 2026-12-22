<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { m } from '#lib/paraglide/messages.js';
	import { findBadgeIcon } from './icons.ts';
	import { BOT_BADGE_ID } from './types.ts';

	const icon = findBadgeIcon(BOT_BADGE_ID);
</script>

<span class="bot-label" title={m.badge_bot_description()}>
	{#if icon}
		<img class="icon" src={icon} alt="" width="24" height="24" draggable="false" />
	{/if}{m.badge_bot_name()}
</span>

<style>
	.bot-label {
		display: inline-block;
		padding-inline: var(--space-1);
		border: var(--border-width-thin) solid var(--color-border);
		border-radius: var(--radius-sm);
		color: var(--color-text-muted);
		font-size: var(--font-size-xs);
		font-weight: var(--font-weight-medium);
		letter-spacing: normal;
		line-height: var(--line-height-snug);
		white-space: nowrap;
	}

	.icon {
		display: inline-block;
		inline-size: 1em;
		block-size: 1em;
		margin-inline-end: var(--space-1);
		vertical-align: text-bottom;
	}
</style>
