<?php

declare(strict_types=1);

final class ReadonlyLiteralNameTwice
{
    public readonly int $value;

    public function __construct()
    {
        $this->{'value'} = 1;
        // @mago-expect analysis:invalid-property-write
        $this->{'value'} = 2;
    }
}

final class ReadonlyLiteralNameThenPlain
{
    public readonly int $value;

    public function __construct()
    {
        $this->{'value'} = 1;
        // @mago-expect analysis:invalid-property-write
        $this->value = 2;
    }
}

final class ReadonlyVariableNameThenPlain
{
    public readonly int $value;

    public function __construct()
    {
        $name = 'value';
        $this->$name = 1;
        // @mago-expect analysis:invalid-property-write
        $this->value = 2;
    }
}

final class ReadonlyLiteralNameOnce
{
    public readonly int $value;

    public function __construct()
    {
        $this->{'value'} = 1;
    }
}
