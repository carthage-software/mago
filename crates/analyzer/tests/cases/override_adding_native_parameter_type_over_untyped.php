<?php

declare(strict_types=1);

class UntypedParameterParent
{
    public function __construct($value)
    {
    }

    public function plain($value): void
    {
    }

    /**
     * @param string $value
     */
    public function documented($value): void
    {
    }

    public function widened($value): void
    {
    }
}

final class UntypedParameterChild extends UntypedParameterParent
{
    public function __construct(int $value)
    {
        parent::__construct($value);
    }

    public function plain(int $value): void // @mago-expect analysis:incompatible-parameter-type
    {
    }

    public function documented(string $value): void // @mago-expect analysis:incompatible-parameter-type
    {
    }

    public function widened(mixed $value): void
    {
    }
}
