<?php

namespace Fixture;

use Closure;

/**
 * @psalm-type Handler = callable(string): void
 */
final class Stream
{
    /** @var resource|null */
    public $context;

    /** @var callable(string): void */
    private $callback;

    /** @var Handler|null */
    private $handler;

    /**
     * @var Closure(string): void
     *
     * @mago-expect analysis:missing-property-type
     */
    private $closure;

    /**
     * @param callable(string): void $callback
     * @param Handler $handler
     * @param Closure(string): void $closure
     */
    public function __construct(callable $callback, callable $handler, Closure $closure)
    {
        $this->callback = $callback;
        $this->handler = $handler;
        $this->closure = $closure;
    }

    /**
     * @param resource $destination
     */
    public function copyTo($destination): void
    {
        fwrite($destination, 'data');
        ($this->callback)('data');
        if ($this->handler !== null) {
            ($this->handler)('data');
        }
        ($this->closure)('data');
    }

    /**
     * @return resource
     */
    public function open()
    {
        $handle = fopen('php://memory', 'r+');
        if ($handle === false) {
            exit(1);
        }

        return $handle;
    }

    /**
     * @param callable(string): void $callback
     *
     * @mago-expect analysis:missing-parameter-type
     */
    public function with($callback): void
    {
        $callback('data');
    }
}
