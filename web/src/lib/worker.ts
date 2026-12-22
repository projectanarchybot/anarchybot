// On its own, so that the first screen downloads nothing else of the notices.
export const registerWorker = (): Promise<ServiceWorkerRegistration> => navigator.serviceWorker.register('/sw.js')
