<?php

declare(strict_types=1);

function quote(mysqli $connection, string $value): string
{
    if (method_exists($connection, 'quote_string')) {
        return $connection->quote_string($value);
    }

    return "'" . $connection->real_escape_string($value) . "'";
}

function quote_unchecked(mysqli $connection, string $value): string
{
    // @mago-expect analysis:unavailable-method
    return $connection->quote_string($value);
}
