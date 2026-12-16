<?php

declare(strict_types=1);

interface RenamedDispatcher
{
    /**
     * @return ($name is null ? array<string, int> : int)
     */
    public function listeners(?string $name = null): array|int;
}

final class RenamedSomeDispatcher implements RenamedDispatcher
{
    // @mago-expect analysis:incompatible-parameter-name
    public function listeners(?string $identifier = null): array|int
    {
        return $identifier === null ? [] : 1;
    }
}

function renamed_one(RenamedSomeDispatcher $dispatcher): int
{
    return $dispatcher->listeners('x');
}

/**
 * @return array<string, int>
 */
function renamed_all(RenamedSomeDispatcher $dispatcher): array
{
    return $dispatcher->listeners();
}
