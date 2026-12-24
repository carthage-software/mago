<?php

declare(strict_types=1);

function memcached_exception(): RuntimeException
{
    return new MemcachedException(message: 'failed', code: 1);
}
