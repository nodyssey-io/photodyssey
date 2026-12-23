import { useCallback } from 'react';
import { defineMessages, useIntl, type MessageDescriptor } from 'react-intl';

export const MINIMUM_PASSWORD_LENGTH = 12;

const messagesByCode = defineMessages({
  invalid_credentials: { id: 'error.invalidCredentials' },
  too_many_attempts: { id: 'error.tooManyAttempts' },
  authentication_required: { id: 'error.authenticationRequired' },
  invalid_current_password: { id: 'error.invalidCurrentPassword' },
  password_too_short: { id: 'error.passwordTooShort' },
  invalid_preferences: { id: 'error.invalidPreferences' },
  origin_not_allowed: { id: 'error.originNotAllowed' },
  not_found: { id: 'error.notFound' },
  malformed_request: { id: 'error.malformedRequest' },
  path_not_allowed: { id: 'error.pathNotAllowed' },
  directory_not_found: { id: 'error.directoryNotFound' },
  source_directory_overlaps: { id: 'error.sourceDirectoryOverlaps' },
  image_not_available: { id: 'error.imageNotAvailable' },
  original_missing: { id: 'error.originalMissing' },
  ref_type_exists: { id: 'error.refTypeExists' },
  ref_type_in_use: { id: 'error.refTypeInUse' },
  ref_exists: { id: 'error.refExists' },
  revision_conflict: { id: 'error.revisionConflict' },
  ref_cycle: { id: 'error.refCycle' },
  invalid_name: { id: 'error.invalidName' },
  text_too_long: { id: 'error.textTooLong' },
  operation_already_undone: { id: 'error.operationAlreadyUndone' },
  share_not_available: { id: 'error.shareNotAvailable' },
  share_session_required: { id: 'error.shareSessionRequired' },
  invalid_expiry: { id: 'error.invalidExpiry' },
  internal_error: { id: 'error.internal' },
  network_error: { id: 'error.network' },
  unknown: { id: 'error.unknown' },
});

function isKnownCode(code: string): code is keyof typeof messagesByCode {
  return Object.hasOwn(messagesByCode, code);
}

export interface TranslatableError {
  code: string;
  retryAfterSeconds: number | null;
}

/** Translates an error of the API by its code; anything else gets the generic message. */
export function useErrorMessage(): (error: unknown) => string {
  const intl = useIntl();
  return useCallback(
    (error: unknown) => {
      if (!isTranslatableError(error) || !isKnownCode(error.code)) {
        return intl.formatMessage(messagesByCode.unknown);
      }
      const seconds = error.retryAfterSeconds;
      if (error.code === 'too_many_attempts' && seconds !== null) {
        return seconds < 60
          ? intl.formatMessage({ id: 'error.tooManyAttemptsSeconds' }, { seconds })
          : intl.formatMessage(
              { id: 'error.tooManyAttemptsMinutes' },
              { minutes: Math.ceil(seconds / 60) },
            );
      }
      const descriptor: MessageDescriptor = messagesByCode[error.code];
      return intl.formatMessage(descriptor, { minimum: MINIMUM_PASSWORD_LENGTH });
    },
    [intl],
  );
}

function isTranslatableError(error: unknown): error is TranslatableError {
  return typeof error === 'object' && error !== null && 'code' in error;
}
