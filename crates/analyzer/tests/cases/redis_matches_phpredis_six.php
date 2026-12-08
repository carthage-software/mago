<?php

declare(strict_types=1);

final class RedisProxy extends Redis
{
    public function flushAll(?bool $sync = null): Redis|bool
    {
        return parent::flushAll($sync);
    }

    public function xrevrange(string $key, string $end, string $start, int $count = -1): Redis|array|bool
    {
        return parent::xrevrange($key, $end, $start, $count);
    }
}

function use_redis(Redis $redis): void
{
    $redis->rename('a', new_name: 'b');
    $redis->flushAll(sync: true);
    $redis->touch('a');
    $redis->swapdb(0, 1);
    $redis->hRandField('hash');
    $redis->geoadd('places', 13.36, 38.11, 'Palermo');
}
