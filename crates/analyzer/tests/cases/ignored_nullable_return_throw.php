<?php

declare(strict_types=1);

/**
 * @return Exception|null
 *
 * @ignore-nullable-return
 */
function failure(): ?Exception
{
    return new Exception('x');
}

/**
 * @return null
 *
 * @ignore-nullable-return
 */
function nothing()
{
    return null;
}

/**
 * @throws Exception
 */
function fail(): never
{
    throw failure();
}

function fail_null(): never
{
    throw nothing();
}

try {
    fail();
} catch (Exception $e) {
    echo $e->getMessage();
}
