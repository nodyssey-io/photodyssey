import { defineMessages, type MessageDescriptor } from 'react-intl';
import type { IndexingFailure, IndexingStatus, SourceDirectory } from '../../generated';

// Read from the shapes that use them, so that the names of the enumerations do not matter.
type BusyState = Exclude<IndexingStatus['state'], 'idle'>;

export const shortStates: Record<BusyState, MessageDescriptor> = defineMessages({
  scanning: { id: 'indexing.short.scanning' },
  processing: { id: 'indexing.short.processing' },
  paused: { id: 'indexing.short.paused' },
});

export const states: Record<BusyState, MessageDescriptor> = defineMessages({
  scanning: { id: 'indexing.state.scanning' },
  processing: { id: 'indexing.state.processing' },
  paused: { id: 'indexing.state.paused' },
});

export const directoryStates: Record<SourceDirectory['state'], MessageDescriptor> = defineMessages({
  available: { id: 'sources.state.available' },
  unavailable: { id: 'sources.state.unavailable' },
});

export const failureReasons: Record<IndexingFailure['reason'], MessageDescriptor> = defineMessages({
  unreadable: { id: 'indexing.failure.unreadable' },
  unsupported: { id: 'indexing.failure.unsupported' },
  damaged: { id: 'indexing.failure.damaged' },
  timeout: { id: 'indexing.failure.timeout' },
  internal: { id: 'indexing.failure.internal' },
});
