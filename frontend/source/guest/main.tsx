import { StrictMode } from 'react';
import { createRoot } from 'react-dom/client';
import '../components/tokens.css';
import '../components/global.css';
import { initializeTheme } from '../components/theme';
import { GuestApplication } from './GuestApplication';
import { shareLinkOf, takeSecret } from './secret';

// Before anything else, so that nothing ever sees it in the address.
const secret = takeSecret(window.location, window.history);

const root = document.getElementById('root');
if (!root) throw new Error('The root element is missing');

// Another link pasted over this one only changes the fragment: the page starts again with it.
window.addEventListener('hashchange', () => {
  if (window.location.hash) window.location.reload();
});

initializeTheme();

createRoot(root).render(
  <StrictMode>
    <GuestApplication shareLinkIdentifier={shareLinkOf(window.location.pathname)} secret={secret} />
  </StrictMode>,
);
