import { useBranding } from "../theme";
import Icon from "./Icon";

// The shop logo when one is set, else the cart on the brand gradient.
export default function BrandLogo() {
  const { branding } = useBranding();
  return branding.logo ? (
    <span className="logo has-image">
      <img src={branding.logo} alt="" />
    </span>
  ) : (
    <span className="logo">
      <Icon name="cart" />
    </span>
  );
}
