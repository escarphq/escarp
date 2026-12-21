// SPDX-License-Identifier: AGPL-3.0-only

interface CopiedPayload {
	copiedAt: number;
	payload: string;
}

type ClipboardMessage = { type: 'request' } | ({ type: 'copied' } & CopiedPayload);

const CHANNEL_NAME = 'rhemon-studio-clipboard';

function readMessage(value: unknown): ClipboardMessage | undefined {
	if (typeof value !== 'object' || value === null) return undefined;
	const { type, copiedAt, payload } = value as Record<string, unknown>;
	if (type === 'request') return { type };
	if (type !== 'copied' || typeof copiedAt !== 'number' || typeof payload !== 'string') {
		return undefined;
	}
	return { type, copiedAt, payload };
}

export class SharedClipboard {
	#latest = $state.raw<CopiedPayload | undefined>();
	#channel: BroadcastChannel | undefined;

	get payload(): string | undefined {
		return this.#latest?.payload;
	}

	connect(): () => void {
		const channel = new BroadcastChannel(CHANNEL_NAME);
		channel.onmessage = (event: MessageEvent<unknown>) => this.#receive(event.data);
		channel.postMessage({ type: 'request' } satisfies ClipboardMessage);
		this.#channel = channel;
		return () => {
			channel.close();
			this.#channel = undefined;
		};
	}

	share(payload: string) {
		this.#latest = { copiedAt: Date.now(), payload };
		this.#announce();
	}

	#announce() {
		if (!this.#latest) return;
		this.#channel?.postMessage({ type: 'copied', ...this.#latest } satisfies ClipboardMessage);
	}

	#receive(data: unknown) {
		const message = readMessage(data);
		if (message?.type === 'request') this.#announce();
		if (message?.type !== 'copied') return;
		const { copiedAt, payload } = message;
		if (copiedAt > (this.#latest?.copiedAt ?? 0)) this.#latest = { copiedAt, payload };
	}
}
