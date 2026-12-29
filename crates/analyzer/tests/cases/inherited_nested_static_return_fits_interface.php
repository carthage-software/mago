<?php

declare(strict_types=1);

interface NestedStaticContract
{
    /** @return list<static> */
    public static function all();

    /** @return array{first: static, rest: list<static>} */
    public function split();

    /** @return list<static> */
    public function wrong();
}

abstract class NestedStaticBase
{
    /** @return list<static> */
    public static function all()
    {
        return [];
    }

    /** @return array{first: static, rest: list<static>} */
    public function split()
    {
        return ['first' => $this, 'rest' => []];
    }

    /** @return list<int> */
    public function wrong() // @mago-expect analysis:incompatible-return-type
    {
        return [];
    }
}

final class NestedStaticChild extends NestedStaticBase implements NestedStaticContract {}
