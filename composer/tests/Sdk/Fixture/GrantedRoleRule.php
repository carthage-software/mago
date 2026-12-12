<?php

declare(strict_types=1);

namespace Mago\Tests\Sdk\Fixture;

use Mago\Sdk\Linter\LintContext;
use Mago\Sdk\Linter\Rule;
use Mago\Sdk\Linter\RuleDefinition;
use Mago\Sdk\Reporting\Issue;
use Mago\Sdk\Reporting\Level;
use Mago\Sdk\Syntax\AttributeExpression;
use Mago\Sdk\Syntax\CallArgument;
use Mago\Sdk\Syntax\CallExpression;
use Mago\Sdk\Syntax\NodeKind;

final class GrantedRoleRule implements Rule
{
    public function getDefinition(): RuleDefinition
    {
        return new RuleDefinition(
            code: 'mago-sdk-test/granted-role',
            name: 'Granted role',
            description: 'Reports the role read from an attribute or a call for the SDK integration test.',
            defaultLevel: Level::Note,
            defaultEnabled: true,
            targets: [NodeKind::Attribute, NodeKind::MethodCall],
        );
    }

    public function lint(LintContext $context): void
    {
        $role = $context->node->kind === NodeKind::Attribute ? self::fromAttribute($context) : self::fromCall($context);
        if ($role === false) {
            return;
        }

        $context->report(Issue::new(
            $role === null ? 'No role.' : 'Role ' . $context->file->getText($role->value) . '.',
            $context->node->span,
        ));
    }

    private static function fromAttribute(LintContext $context): false|CallArgument|null
    {
        $attribute = AttributeExpression::fromNode($context->file, $context->node);
        if ($context->file->getResolvedName($attribute->name)?->name !== 'App\\IsGranted') {
            return false;
        }

        return $attribute->getArgument(0, 'attribute');
    }

    private static function fromCall(LintContext $context): false|CallArgument|null
    {
        $call = CallExpression::fromNode($context->file, $context->node);
        if ($call->getName($context->file) !== 'denyAccessUnlessGranted') {
            return false;
        }

        return $call->getArgument(0, 'attribute');
    }
}
