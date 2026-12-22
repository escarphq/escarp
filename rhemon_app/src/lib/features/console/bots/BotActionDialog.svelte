<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import TextArea from '#lib/components/ui/TextArea.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import {
		ACTION_DONE,
		ACTION_INVALID,
		failAction,
		type ActionOutcome
	} from '../action-outcome.ts';
	import ConsoleActionDialog from '../ConsoleActionDialog.svelte';
	import { describeBotAction, runBotAction, type BotAction } from './actions.ts';
	import type { Bot } from './api.ts';
	import { describeBotFailure, isRejectedText } from './failures.ts';
	import { readModerationText } from './moderation-text.ts';

	interface Props {
		action: BotAction;
		bot: Bot;
		ondone: (bot: Bot | null) => void;
		onstale: () => void;
		onclose: () => void;
	}

	let { action, bot, ondone, onstale, onclose }: Props = $props();

	let text = $state('');
	let textError = $state<string>();
	let changed: Bot | null = null;

	const described = $derived(describeBotAction(action, bot));

	async function run(): Promise<ActionOutcome> {
		const field = described.field;
		const read = field
			? readModerationText(text, field.required)
			: { ok: true as const, text: null };
		textError = read.ok ? undefined : read.error;
		if (!read.ok) return ACTION_INVALID;
		const result = await runBotAction(action, bot, read.text);
		if (result.ok) {
			changed = result.value;
			return ACTION_DONE;
		}
		if (field && isRejectedText(result.failure)) {
			textError = describeBotFailure(result.failure);
			return ACTION_INVALID;
		}
		return failAction(result.failure, describeBotFailure(result.failure));
	}
</script>

{#snippet textField()}
	{#if described.field}
		<TextArea
			label={described.field.label}
			hint={described.field.hint}
			dir="auto"
			bind:value={text}
			error={textError}
		/>
	{/if}
{/snippet}

<ConsoleActionDialog
	title={described.title}
	description={described.description}
	confirmLabel={described.confirmLabel}
	failureTitle={m.console_bots_action_failed()}
	{run}
	ondone={() => ondone(changed)}
	{onstale}
	{onclose}
	fields={described.field ? textField : undefined}
/>
