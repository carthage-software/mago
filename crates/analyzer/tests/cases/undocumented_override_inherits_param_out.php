<?php

declare(strict_types=1);

interface ParamOutWrapper
{
    /**
     * @param int $value
     * @param-out list<int> $value
     */
    public function wrap(mixed &$value): void;
}

final class ParamOutListWrapper implements ParamOutWrapper
{
    public function wrap(mixed &$value): void
    {
        $value = [$value];
    }
}

/** @return list<int> */
function param_out_inherited(): array
{
    $v = 1;
    (new ParamOutListWrapper())->wrap($v);

    return $v;
}
