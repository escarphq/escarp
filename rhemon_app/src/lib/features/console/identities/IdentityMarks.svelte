<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { m } from '#lib/paraglide/messages.js';
	import StateMark from '../StateMark.svelte';
	import type { Identity } from './api.ts';

	interface Props {
		identity: Identity;
	}

	let { identity }: Props = $props();

	const BOT_KIND = 'bot';
</script>

<ul aria-label={m.console_accounts_marks()}>
	<li>
		<StateMark
			label={identity.kind === BOT_KIND ? m.console_accounts_bot() : m.console_accounts_user()}
		/>
	</li>
	{#if identity.verified}
		<li><StateMark label={m.console_accounts_verified()} /></li>
	{:else}
		<li><StateMark label={m.console_accounts_unverified()} emphasized /></li>
	{/if}
	{#if identity.restricted}
		<li><StateMark label={m.console_accounts_restricted()} emphasized /></li>
	{/if}
</ul>

<style>
	ul {
		display: flex;
		flex-wrap: wrap;
		gap: var(--space-1);
		margin: 0;
		padding: 0;
		list-style: none;
	}
</style>
