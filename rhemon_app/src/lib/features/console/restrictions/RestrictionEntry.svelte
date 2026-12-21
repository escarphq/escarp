<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { resolve } from '$app/paths';
	import { m } from '#lib/paraglide/messages.js';
	import NoticeDetails from '../notice/NoticeDetails.svelte';
	import StateMark from '../StateMark.svelte';
	import { ACTIVE_RESTRICTION, type Restriction } from './api.ts';

	interface Props {
		restriction: Restriction;
		linked?: boolean;
	}

	let { restriction, linked = false }: Props = $props();

	const EXPIRED_STATE = 'expired';

	const active = $derived(restriction.state === ACTIVE_RESTRICTION);
	const expired = $derived(restriction.state === EXPIRED_STATE);
	const stateLabel = $derived(
		active
			? m.console_state_active()
			: expired
				? m.console_state_expired()
				: m.console_state_lifted()
	);
</script>

<div class="entry">
	<p class="summary">
		{#if linked}
			<a
				href={resolve('/console/accounts/[username]', {
					username: restriction.identity.username
				})}
			>
				{restriction.identity.username}
			</a>
		{/if}
		<StateMark label={stateLabel} emphasized={active} />
	</p>
	<NoticeDetails
		record={restriction}
		reasonLabel={m.console_restriction_reason()}
		endedLabel={expired ? m.console_state_expired() : m.console_state_lifted()}
		endNote={restriction.endNote}
	/>
</div>

<style>
	.entry {
		display: grid;
		gap: var(--space-3);
	}

	.summary {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		gap: var(--space-1) var(--space-3);
		overflow-wrap: anywhere;
	}

	a {
		font-weight: var(--font-weight-medium);
	}
</style>
