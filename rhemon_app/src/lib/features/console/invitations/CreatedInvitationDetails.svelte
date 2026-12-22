<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import Notice from '#lib/components/ui/Notice.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import type { CreatedInvitation } from './api.ts';
	import CopyField from './CopyField.svelte';

	interface Props {
		created: CreatedInvitation;
	}

	let { created }: Props = $props();
</script>

<div class="created">
	<Notice title={m.console_invitations_created_once_title()}>
		{m.console_invitations_created_once_text()}
	</Notice>
	{#if created.invitation.email}
		<p>{m.console_invitations_created_personal({ email: created.invitation.email })}</p>
	{:else}
		<p>{m.console_invitations_created_transferable()}</p>
	{/if}
	<CopyField label={m.console_invitations_link()} value={created.link} />
	<CopyField label={m.console_invitations_code()} value={created.code} />
</div>

<style>
	.created {
		display: grid;
		gap: var(--space-4);
	}

	p {
		overflow-wrap: anywhere;
	}
</style>
