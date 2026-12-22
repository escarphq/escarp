<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import Button from '#lib/components/ui/Button.svelte';
	import Dialog from '#lib/components/ui/Dialog.svelte';
	import FormAlert from '#lib/features/auth/FormAlert.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import { revokeInvitation, type Invitation } from './api.ts';
	import { describeInvitationFailure } from './failures.ts';
	import { describeInvitationKind } from './labels.ts';

	interface Props {
		invitation: Invitation;
		onrevoked: () => void;
		onclose: () => void;
	}

	let { invitation, onrevoked, onclose }: Props = $props();

	let failure = $state<string | null>(null);
	let revoking = $state(false);

	const target = $derived(
		[describeInvitationKind(invitation.kind), invitation.email].filter(Boolean).join(' · ')
	);

	async function revoke() {
		if (revoking) return;
		failure = null;
		revoking = true;
		const result = await revokeInvitation(invitation.id);
		revoking = false;
		if (result.ok) onrevoked();
		else failure = describeInvitationFailure(result.failure).message;
	}
</script>

<Dialog
	title={m.console_invitations_revoke_title()}
	description={invitation.status === 'pending_verification'
		? m.console_invitations_revoke_pending_text()
		: m.console_invitations_revoke_text()}
	busy={revoking}
	{onclose}
>
	{#snippet children(close)}
		<div class="content">
			<p class="target">{target}</p>
			{#if failure}
				<FormAlert title={m.console_invitations_revoke_failed()} message={failure} />
			{/if}
			<div class="actions">
				<Button disabled={revoking} onclick={close}>{m.console_cancel()}</Button>
				<Button variant="primary" pending={revoking} onclick={() => void revoke()}>
					{m.console_invitations_revoke()}
				</Button>
			</div>
		</div>
	{/snippet}
</Dialog>

<style>
	.content {
		display: grid;
		gap: var(--space-4);
	}

	.target {
		overflow-wrap: anywhere;
	}

	.actions {
		display: flex;
		flex-wrap: wrap;
		justify-content: flex-end;
		gap: var(--space-2);
	}
</style>
