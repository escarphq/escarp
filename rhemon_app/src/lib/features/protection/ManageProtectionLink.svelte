<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { resolve } from '$app/paths';
	import { getAccountSession } from '#lib/features/auth/account-session.svelte.ts';
	import { getConsoleAccess } from '#lib/features/console/console-access.svelte.ts';
	import { m } from '#lib/paraglide/messages.js';

	interface Props {
		article: string;
	}

	let { article }: Props = $props();

	const session = getAccountSession();
	const access = getConsoleAccess();

	$effect(() => {
		if (session.account) void access.ensure(session.account.id);
	});
</script>

{#if access.can('articles.protect')}
	<a href={resolve('/console/protection/[article]', { article })}>{m.protection_manage()}</a>
{/if}
