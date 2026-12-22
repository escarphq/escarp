<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import InlineMessage from '#lib/i18n/InlineMessage.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import type { BotState, PublicBot } from './api.ts';
	import ProfileLink from './ProfileLink.svelte';

	interface Props {
		bot: PublicBot;
	}

	let { bot }: Props = $props();

	const STATE_TEXTS: Record<Exclude<BotState, 'active'>, () => string> = {
		paused: m.profile_bot_paused,
		disabled: m.profile_bot_disabled,
		retired: m.profile_bot_retired
	};

	const stateText = $derived(
		bot.state === null || bot.state === 'active' ? null : STATE_TEXTS[bot.state]()
	);
	const sourceText = $derived(bot.sourceUrl?.replace(/^https:\/\//, '').replace(/\/$/, ''));
</script>

{#if stateText}
	<p class="state">{stateText}</p>
{/if}
{#if bot.owner}
	<p>
		<InlineMessage message={(owner: string) => m.profile_bot_operator({ owner })}>
			<ProfileLink username={bot.owner} />
		</InlineMessage>
	</p>
{/if}
{#if bot.sourceUrl}
	<p>
		<InlineMessage message={(link: string) => m.profile_bot_source({ link })}>
			<a href={bot.sourceUrl} rel="external nofollow ugc noopener">{sourceText}</a>
		</InlineMessage>
	</p>
{/if}

<style>
	.state {
		color: var(--color-text);
	}

	a {
		overflow-wrap: anywhere;
	}
</style>
