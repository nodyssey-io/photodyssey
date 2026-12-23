import { QueryClientProvider } from '@tanstack/react-query';
import { RouterProvider, type RouterHistory } from '@tanstack/react-router';
import { useState } from 'react';
import { useSession } from '../features/account/session';
import { adminSource } from '../features/library/adminSource';
import { LibrarySourceContext } from '../features/library/source';
import { LocalizationProvider } from '../localization/LocalizationProvider';
import { createQueryClient } from './queryClient';
import { createApplicationRouter } from './router';

export function Application({ history }: { history?: RouterHistory }) {
  const [queryClient] = useState(createQueryClient);
  const [router] = useState(() => createApplicationRouter(queryClient, history));
  return (
    <QueryClientProvider client={queryClient}>
      <LibrarySourceContext value={adminSource}>
        <LocalizedApplication router={router} />
      </LibrarySourceContext>
    </QueryClientProvider>
  );
}

function LocalizedApplication({ router }: { router: ReturnType<typeof createApplicationRouter> }) {
  const session = useSession();
  return (
    <LocalizationProvider accountPreferences={session?.account.preferences ?? null}>
      <RouterProvider router={router} />
    </LocalizationProvider>
  );
}
