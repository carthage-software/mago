<?php

declare(strict_types=1);

/**
 * @template-contravariant T
 */
interface VarianceConsumer
{
    /**
     * @param T $value
     */
    public function consume(mixed $value): void;
}

/**
 * @template T
 *
 * @param T $value
 * @param callable(T): void $handler
 *
 * @return callable(T): void
 */
function variance_handler(mixed $value, callable $handler): callable
{
    $handler($value);

    return $handler;
}

/**
 * @template T
 *
 * @param T $value
 * @param VarianceConsumer<T> $consumer
 *
 * @return VarianceConsumer<T>
 */
function variance_consumer(mixed $value, VarianceConsumer $consumer): VarianceConsumer
{
    $consumer->consume($value);

    return $consumer;
}

/**
 * @param callable(int|string): void $handler
 */
function variance_takes_handler(callable $handler): void
{
    $handler(1);
}

/**
 * @param VarianceConsumer<int|string> $consumer
 */
function variance_takes_consumer(VarianceConsumer $consumer): void
{
    $consumer->consume(1);
}

/**
 * @param callable(int|string): void $handler
 * @param VarianceConsumer<int|string> $consumer
 */
function variance_calls(callable $handler, VarianceConsumer $consumer): void
{
    variance_takes_handler(variance_handler(1, $handler));
    variance_takes_consumer(variance_consumer(1, $consumer));
}
