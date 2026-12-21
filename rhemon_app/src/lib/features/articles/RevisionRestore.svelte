<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { RHEMON_STUDIO_ENABLED } from '$app/env/public';
	import Button from '#lib/components/ui/Button.svelte';
	import { getAccountSession } from '#lib/features/auth/account-session.svelte.ts';
	import { m } from '#lib/paraglide/messages.js';
	import type { ArticleAddress } from './address.ts';
	import type { RevisionInfo } from './api.ts';
	import RestoreDialog from './RestoreDialog.svelte';

	interface Props {
		address: ArticleAddress;
		revision: RevisionInfo;
		headRevisionId: string;
	}

	let { address, revision, headRevisionId }: Props = $props();

	const session = getAccountSession();

	let open = $state(false);
</script>

{#if RHEMON_STUDIO_ENABLED && session.status === 'signed-in'}
	<Button onclick={() => (open = true)}>{m.revision_restore_action()}</Button>
	{#if open}
		<RestoreDialog {address} {revision} {headRevisionId} onclose={() => (open = false)} />
	{/if}
{/if}
