<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { onMount, tick } from 'svelte';
	import Button from '#lib/components/ui/Button.svelte';
	import SelectField from '#lib/components/ui/SelectField.svelte';
	import StatusMessage from '#lib/features/account-settings/StatusMessage.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import ConsolePanel from '../ConsolePanel.svelte';
	import { CursorList } from '../cursor-list.svelte.ts';
	import CursorListView from '../CursorListView.svelte';
	import {
		INVITATION_KINDS,
		INVITATION_STATUSES,
		loadInvitations,
		type Invitation,
		type InvitationKind,
		type InvitationStatus
	} from './api.ts';
	import CreateInvitationDialog from './CreateInvitationDialog.svelte';
	import InvitationEntry from './InvitationEntry.svelte';
	import { describeInvitationKind, describeInvitationStatus } from './labels.ts';
	import RevokeInvitationDialog from './RevokeInvitationDialog.svelte';

	const ANY = '';

	let status = $state<InvitationStatus | typeof ANY>(ANY);
	let kind = $state<InvitationKind | typeof ANY>(ANY);
	let creating = $state(false);
	let revoking = $state.raw<Invitation | null>(null);
	let announcement = $state<string | null>(null);
	let heading = $state<HTMLHeadingElement>();

	const list = new CursorList<Invitation>((cursor) =>
		loadInvitations({ status: status || null, kind: kind || null }, cursor)
	);
	const filtered = $derived(status !== ANY || kind !== ANY);

	onMount(() => void list.reload());

	function showFiltered() {
		list.clear();
		void list.reload();
	}

	async function finishRevoking() {
		revoking = null;
		announcement = m.console_invitations_revoked_message();
		await tick();
		heading?.focus();
		await list.reload();
	}
</script>

<ConsolePanel
	title={m.console_invitations_title()}
	description={m.console_invitations_description()}
	bind:heading
>
	{#snippet actions()}
		<Button variant="primary" onclick={() => (creating = true)}>
			{m.console_invitations_create()}
		</Button>
	{/snippet}
	<StatusMessage message={announcement} />
	<div class="filters">
		<SelectField
			label={m.console_invitations_status()}
			options={[
				{ value: ANY, label: m.console_filter_any() },
				...INVITATION_STATUSES.map((value) => ({
					value,
					label: describeInvitationStatus(value)
				}))
			]}
			bind:value={status}
			onchange={showFiltered}
		/>
		<SelectField
			label={m.console_invitations_kind()}
			options={[
				{ value: ANY, label: m.console_filter_any() },
				...INVITATION_KINDS.map((value) => ({ value, label: describeInvitationKind(value) }))
			]}
			bind:value={kind}
			onchange={showFiltered}
		/>
	</div>
	<CursorListView
		{list}
		label={m.console_invitations_title()}
		failureTitle={m.console_invitations_load_failed()}
		empty={filtered ? m.console_invitations_none_filtered() : m.console_invitations_none()}
	>
		{#snippet entry(invitation: Invitation)}
			<InvitationEntry {invitation} onrevoke={() => (revoking = invitation)} />
		{/snippet}
	</CursorListView>
</ConsolePanel>

{#if creating}
	<CreateInvitationDialog
		oncreated={() => {
			announcement = null;
			void list.reload();
		}}
		onclose={() => (creating = false)}
	/>
{/if}

{#if revoking}
	<RevokeInvitationDialog
		invitation={revoking}
		onrevoked={() => void finishRevoking()}
		onclose={() => {
			revoking = null;
			void list.reload();
		}}
	/>
{/if}

<style>
	.filters {
		display: flex;
		flex-wrap: wrap;
		gap: var(--space-3) var(--space-4);
	}

	.filters > :global(*) {
		flex: 0 1 var(--size-drawer);
		min-inline-size: 0;
	}
</style>
