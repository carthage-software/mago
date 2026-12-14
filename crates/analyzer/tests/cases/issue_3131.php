<?php

declare(strict_types=1);

abstract class Issue3131Base
{
    protected const string LABEL = 'label';

    protected string $name = 'name';

    protected static string $shared = 'shared';

    private string $secret = 'secret';

    protected function randomMachineName(): string
    {
        return 'random';
    }

    protected static function build(): string
    {
        return 'built';
    }

    private function hidden(): string
    {
        return $this->secret;
    }

    public function reveal(): string
    {
        return $this->hidden();
    }
}

final class Issue3131Child extends Issue3131Base
{
    protected function own(): string
    {
        return 'own';
    }

    #[Override]
    protected function randomMachineName(): string
    {
        return 'child';
    }

    public function describe(): string
    {
        return $this->own() . $this->randomMachineName();
    }
}

trait Issue3131Trait
{
    public function method(): string
    {
        assert($this instanceof Issue3131Base);

        return $this->randomMachineName();
    }

    public function staticMethod(): string
    {
        assert($this instanceof Issue3131Base);

        return $this::build();
    }

    public function constant(): string
    {
        assert($this instanceof Issue3131Base);

        return $this::LABEL;
    }

    public function staticProperty(): string
    {
        assert($this instanceof Issue3131Base);

        return $this::$shared;
    }

    public function property(): string
    {
        assert($this instanceof Issue3131Base);

        $this->name = 'changed';

        return $this->name;
    }

    public function viaCondition(): string
    {
        if ($this instanceof Issue3131Base) {
            return $this->randomMachineName() . $this->name;
        }

        return '';
    }

    public function otherReceiver(Issue3131Base $other, Issue3131Child $child): string
    {
        assert($this instanceof Issue3131Base);

        return $other->randomMachineName() . $child->randomMachineName();
    }

    public function privateMethod(): string
    {
        assert($this instanceof Issue3131Base);

        // @mago-expect analysis:invalid-method-access
        return $this->hidden();
    }

    public function declaredByDescendant(Issue3131Child $child): string
    {
        assert($this instanceof Issue3131Base);

        // @mago-expect analysis:invalid-method-access
        return $child->own();
    }

    public function withoutNarrowing(Issue3131Base $other): string
    {
        // @mago-expect analysis:invalid-method-access
        return $other->randomMachineName();
    }
}

final class Issue3131Test extends Issue3131Base
{
    use Issue3131Trait;
}
