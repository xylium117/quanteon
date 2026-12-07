import React, { forwardRef, type HTMLAttributes, type ReactNode } from "react";
import { motion } from "framer-motion";
import { cn } from "@/utils/cn";

export type CardVariant = "elevated" | "bordered" | "flat";
export type CardPadding = "none" | "sm" | "md" | "lg";

export interface CardHeaderProps extends Omit<HTMLAttributes<HTMLDivElement>, 'title'> {
  title?: ReactNode;
  subtitle?: ReactNode;
  action?: ReactNode;
}

export interface CardContentProps extends HTMLAttributes<HTMLDivElement> {}

export interface CardFooterProps extends HTMLAttributes<HTMLDivElement> {}

export interface CardProps extends Omit<
  HTMLAttributes<HTMLDivElement>,
  'onAnimationStart' | 'onDrag' | 'onDragEnd' | 'onDragStart'
> {
  variant?: CardVariant;
  padding?: CardPadding;
  hoverable?: boolean;
  header?: ReactNode | CardHeaderProps;
  footer?: ReactNode | CardFooterProps;
  children: ReactNode;
}

const variantStyles: Record<CardVariant, string> = {
  elevated:
    "bg-quanteon-bg-elevated shadow-lg border border-quanteon-border/50",
  bordered: "bg-quanteon-bg-secondary border border-quanteon-border",
  flat: "bg-transparent border-none",
};

const paddingStyles: Record<CardPadding, string> = {
  none: "",
  sm: "p-4",
  md: "p-6",
  lg: "p-8",
};

export const CardHeader = forwardRef<HTMLDivElement, CardHeaderProps>(
  ({ title, subtitle, action, className, children, ...props }, ref) => {
    if (children) {
      return (
        <div
          ref={ref}
          className={cn(
            "flex items-start justify-between gap-4 mb-4",
            className,
          )}
          {...props}
        >
          {children}
        </div>
      );
    }

    return (
      <div
        ref={ref}
        className={cn("flex items-start justify-between gap-4 mb-4", className)}
        {...props}
      >
        <div className="flex-1 min-w-0">
          {title && (
            <h3 className="text-quanteon-text-primary font-semibold truncate">
              {title}
            </h3>
          )}
          {subtitle && (
            <p className="text-quanteon-text-secondary text-sm mt-1">
              {subtitle}
            </p>
          )}
        </div>
        {action && <div className="flex-shrink-0 ml-4">{action}</div>}
      </div>
    );
  },
);

CardHeader.displayName = "CardHeader";

export const CardContent = forwardRef<HTMLDivElement, CardContentProps>(
  ({ className, children, ...props }, ref) => (
    <div
      ref={ref}
      className={cn("text-quanteon-text-primary", className)}
      {...props}
    >
      {children}
    </div>
  ),
);

CardContent.displayName = "CardContent";

export const CardFooter = forwardRef<HTMLDivElement, CardFooterProps>(
  ({ className, children, ...props }, ref) => (
    <div
      ref={ref}
      className={cn(
        "flex items-center justify-end gap-2 mt-4 pt-4 border-t border-quanteon-border/50",
        className,
      )}
      {...props}
    >
      {children}
    </div>
  ),
);

CardFooter.displayName = "CardFooter";

const CardBase = forwardRef<HTMLDivElement, CardProps>(
  (
    {
      variant = "elevated",
      padding = "md",
      hoverable = false,
      header,
      footer,
      children,
      className,
      ...props
    },
    ref,
  ) => {
    const hasHeader =
      React.isValidElement(header) || (header && typeof header === "object");
    const hasFooter =
      React.isValidElement(footer) || (footer && typeof footer === "object");

    const headerElement = hasHeader ? (
      header
    ) : header ? (
      <CardHeader>{header}</CardHeader>
    ) : null;

    const footerElement = hasFooter ? (
      footer
    ) : footer ? (
      <CardFooter>{footer}</CardFooter>
    ) : null;

    const content = (
      <>
        {headerElement}
        <CardContent>{children}</CardContent>
        {footerElement}
      </>
    );

    const paddedContent =
      padding === "none" ? (
        content
      ) : (
        <div className={paddingStyles[padding]}>{content}</div>
      );

    if (hoverable) {
      return (
        <motion.div
          ref={ref}
          className={cn(
            "rounded-xl transition-all duration-300 cursor-pointer",
            "hover:shadow-xl hover:-translate-y-1",
            "focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-quanteon-primary/40 focus-visible:ring-offset-2 focus-visible:ring-offset-quanteon-bg",
            variantStyles[variant],
            className,
          )}
          whileHover={{ y: -4, boxShadow: "0 20px 40px -10px rgba(0,0,0,0.4)" }}
          whileTap={{ scale: 0.98 }}
          {...props}
        >
          {paddedContent}
        </motion.div>
      );
    }

    return (
      <div
        ref={ref}
        className={cn("rounded-xl", variantStyles[variant], className)}
        {...props}
      >
        {paddedContent}
      </div>
    );
  },
);

CardBase.displayName = "Card";

export const Card = Object.assign(CardBase, {
  Header: CardHeader,
  Content: CardContent,
  Footer: CardFooter,
});
