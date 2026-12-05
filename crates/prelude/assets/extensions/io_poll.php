<?php

namespace Io {
    use Mago;

    #[Mago\AvailableSince(80600)]
    class IoException extends \Exception {}
}

namespace Io\Poll {
    use Mago;

    #[Mago\AvailableSince(80600)]
    enum Backend
    {
        case Auto;
        case Poll;
        case Epoll;
        case Kqueue;
        case EventPorts;
        case WSAPoll;

        /**
         * @return list<Backend>
         */
        public static function getAvailableBackends(): array {}

        public function isAvailable(): bool {}

        public function supportsEdgeTriggering(): bool {}
    }

    #[Mago\AvailableSince(80600)]
    enum Event
    {
        case Read;
        case Write;
        case Error;
        case HangUp;
        case ReadHangUp;
        case OneShot;
        case EdgeTriggered;
    }

    #[Mago\AvailableSince(80600)]
    interface Handle {}

    #[Mago\AvailableSince(80600)]
    final class Watcher
    {
        final private function __construct() {}

        public function getHandle(): Handle {}

        /**
         * @return list<Event>
         */
        public function getWatchedEvents(): array {}

        /**
         * @return list<Event>
         */
        public function getTriggeredEvents(): array {}

        public function getData(): mixed {}

        public function hasTriggered(Event $event): bool {}

        public function isActive(): bool {}

        public function modify(array $events, mixed $data = null): void {}

        public function modifyEvents(array $events): void {}

        public function modifyData(mixed $data): void {}

        public function remove(): void {}
    }

    #[Mago\AvailableSince(80600)]
    final class Context
    {
        public function __construct(Backend $backend = Backend::Auto) {}

        public function add(Handle $handle, array $events, mixed $data = null): Watcher {}

        /**
         * @return list<Watcher>
         */
        public function wait(?\Time\Duration $timeout = null, ?int $maxEvents = null): array {}

        public function getBackend(): Backend {}
    }

    #[Mago\AvailableSince(80600)]
    class PollException extends \Io\IoException {}

    #[Mago\AvailableSince(80600)]
    abstract class FailedPollOperationException extends PollException
    {
        public const int ERROR_NONE = 0;
        public const int ERROR_SYSTEM = 1;
        public const int ERROR_NOMEM = 2;
        public const int ERROR_INVALID = 3;
        public const int ERROR_EXISTS = 4;
        public const int ERROR_NOTFOUND = 5;
        public const int ERROR_TIMEOUT = 6;
        public const int ERROR_INTERRUPTED = 7;
        public const int ERROR_PERMISSION = 8;
        public const int ERROR_TOOBIG = 9;
        public const int ERROR_AGAIN = 10;
        public const int ERROR_NOSUPPORT = 11;
    }

    #[Mago\AvailableSince(80600)]
    class FailedContextInitializationException extends FailedPollOperationException {}

    #[Mago\AvailableSince(80600)]
    class FailedHandleAddException extends FailedPollOperationException {}

    #[Mago\AvailableSince(80600)]
    class FailedWatcherModificationException extends FailedPollOperationException {}

    #[Mago\AvailableSince(80600)]
    class FailedPollWaitException extends FailedPollOperationException {}

    #[Mago\AvailableSince(80600)]
    class BackendUnavailableException extends PollException {}

    #[Mago\AvailableSince(80600)]
    class InactiveWatcherException extends PollException {}

    #[Mago\AvailableSince(80600)]
    class HandleAlreadyWatchedException extends PollException {}

    #[Mago\AvailableSince(80600)]
    class InvalidHandleException extends PollException {}
}

namespace {
    #[Mago\AvailableSince(80600)]
    final class StreamPollHandle implements Io\Poll\Handle
    {
        /**
         * @param resource $stream
         */
        public function __construct($stream) {}

        /**
         * @return resource
         */
        public function getStream() {}

        public function isValid(): bool {}
    }
}
