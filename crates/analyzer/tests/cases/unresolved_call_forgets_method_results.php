<?php

declare(strict_types=1);

/**
 * @mago-expect analysis:non-existent-class-like
 * @mago-expect analysis:invalid-method-access(3)
 *
 * @throws RuntimeException
 */
function unresolved_call_forgets_method_results(\Missing\Connection $connection): void
{
    if ($connection->isConnected()) {
        return;
    }

    $connection->connect('localhost');

    if (!$connection->isConnected()) {
        throw new \RuntimeException('Not connected.');
    }
}

/**
 * @mago-expect analysis:non-existent-class-like
 * @mago-expect analysis:invalid-method-access(2)
 * @mago-expect analysis:non-existent-function
 *
 * @throws RuntimeException
 */
function unknown_function_forgets_method_results(\Missing\Connection $connection): void
{
    if ($connection->isConnected()) {
        return;
    }

    missing_connect();

    if (!$connection->isConnected()) {
        throw new \RuntimeException('Not connected.');
    }
}
