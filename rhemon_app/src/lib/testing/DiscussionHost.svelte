<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import type { ComponentProps } from 'svelte';
	import { AccountSession, setAccountSession } from '#lib/features/auth/account-session.svelte.ts';
	import { ConsoleAccess, setConsoleAccess } from '#lib/features/console/console-access.svelte.ts';
	import DiscussionView from '#lib/features/discussions/DiscussionView.svelte';

	let props: ComponentProps<typeof DiscussionView> = $props();

	setAccountSession(new AccountSession());
	setConsoleAccess(new ConsoleAccess());
</script>

<DiscussionView {...props} />
