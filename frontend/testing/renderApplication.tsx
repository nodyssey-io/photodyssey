import { createMemoryHistory } from '@tanstack/react-router';
import { render } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { Application } from '../source/application/Application';

export function renderApplication(path = '/') {
  const history = createMemoryHistory({ initialEntries: [path] });
  const user = userEvent.setup();
  render(<Application history={history} />);
  return { history, user };
}
