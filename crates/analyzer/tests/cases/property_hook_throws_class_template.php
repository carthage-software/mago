<?php

declare(strict_types=1);

/**
 * @template T of Throwable
 */
final class Failing
{
    /**
     * @param T $error
     */
    public function __construct(
        private readonly Throwable $error,
    ) {}

    public int $value {
        /** @throws T */
        get => throw $this->error;
    }
}
